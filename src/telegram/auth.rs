//! Authorization state machine for Telegram.
//!
//! Handles the TDLib authorization flow:
//! 1. setTdlibParameters
//! 2. Phone number entry
//! 3. Verification code
//! 4. Optional 2FA password
//! 5. Ready!

use serde_json::{json, Value};
use std::rc::Rc;
use std::cell::RefCell;

use super::types::AuthState;
use crate::tdlib::TdClient;

/// Shared reference to a TdClient
pub type SharedClient = Rc<RefCell<TdClient>>;

/// Handles authorization-related TDLib requests.
pub struct AuthHandler {
    client: SharedClient,
    api_id: i32,
    api_hash: String,
    database_directory: String,
    files_directory: String,
}

impl AuthHandler {
    pub fn new(
        client: SharedClient,
        api_id: i32,
        api_hash: String,
        database_directory: String,
        files_directory: String,
    ) -> Self {
        Self {
            client,
            api_id,
            api_hash,
            database_directory,
            files_directory,
        }
    }

    /// Parses an authorization state update from TDLib.
    pub fn parse_auth_state(update: &Value) -> Option<AuthState> {
        let state = update.get("authorization_state")?;
        let state_type = state.get("@type")?.as_str()?;

        Some(match state_type {
            "authorizationStateWaitTdlibParameters" => AuthState::WaitTdlibParameters,
            "authorizationStateWaitPhoneNumber" => AuthState::WaitPhoneNumber,
            "authorizationStateWaitCode" => {
                let code_info = state
                    .get("code_info")
                    .and_then(|c| c.get("type"))
                    .and_then(|t| t.get("@type"))
                    .and_then(|t| t.as_str())
                    .unwrap_or("unknown");
                AuthState::WaitCode {
                    code_info: code_info.to_string(),
                }
            }
            "authorizationStateWaitPassword" => {
                let hint = state
                    .get("password_hint")
                    .and_then(|h| h.as_str())
                    .unwrap_or("")
                    .to_string();
                AuthState::WaitPassword { hint }
            }
            "authorizationStateWaitRegistration" => AuthState::WaitRegistration,
            "authorizationStateReady" => AuthState::Ready,
            "authorizationStateClosing" => AuthState::Closing,
            "authorizationStateClosed" => AuthState::Closed,
            _ => return None,
        })
    }

    /// Sends TDLib parameters (first step after client creation).
    pub fn send_tdlib_parameters(&self) {
        self.client.borrow().send(json!({
            "@type": "setTdlibParameters",
            "database_directory": self.database_directory,
            "files_directory": self.files_directory,
            "use_message_database": true,
            "use_secret_chats": true,
            "api_id": self.api_id,
            "api_hash": self.api_hash,
            "system_language_code": "en",
            "device_model": "Desktop",
            "system_version": "Linux",
            "application_version": env!("CARGO_PKG_VERSION"),
            "use_file_database": true,
            "use_chat_info_database": true,
        }));
    }

    /// Sends the phone number for authentication.
    pub fn send_phone_number(&self, phone_number: &str) {
        self.client.borrow().send(json!({
            "@type": "setAuthenticationPhoneNumber",
            "phone_number": phone_number,
            "settings": {
                "@type": "phoneNumberAuthenticationSettings",
                "allow_flash_call": false,
                "allow_missed_call": false,
                "is_current_phone_number": false,
                "has_unknown_phone_number": false,
                "allow_sms_retriever_api": false,
            }
        }));
    }

    /// Sends the verification code.
    pub fn send_code(&self, code: &str) {
        self.client.borrow().send(json!({
            "@type": "checkAuthenticationCode",
            "code": code
        }));
    }

    /// Sends the 2FA password.
    pub fn send_password(&self, password: &str) {
        self.client.borrow().send(json!({
            "@type": "checkAuthenticationPassword",
            "password": password
        }));
    }

    /// Logs out the current user.
    pub fn log_out(&self) {
        self.client.borrow().send(json!({
            "@type": "logOut"
        }));
    }
}
