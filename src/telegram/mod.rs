#![allow(dead_code)]
//! Telegram service layer.
//!
//! This module provides the business logic for interacting with Telegram
//! via TDLib. It handles:
//! - Authorization flow
//! - Receiving and dispatching updates
//! - Sending messages (no destructive actions)
//! - Managing chats and users

mod api;
mod auth;
mod callbacks;
mod handlers;
mod parsers;
mod types;

pub use auth::{AuthHandler, SharedClient};
pub use callbacks::*;
pub use types::*;

use gtk::glib;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::tdlib::TdClient;

/// The main Telegram service.
///
/// Manages the TDLib client and dispatches updates to registered callbacks.
pub struct TelegramService {
    pub(crate) client: SharedClient,
    pub(crate) auth_handler: AuthHandler,
    pub(crate) auth_state: RefCell<AuthState>,
    pub(crate) connection_state: RefCell<ConnectionState>,

    // Caches
    pub(crate) users: RefCell<HashMap<i64, User>>,
    pub(crate) chats: RefCell<HashMap<i64, Chat>>,
    pub(crate) messages: RefCell<HashMap<(i64, i64), Message>>,
    pub(crate) current_user_id: RefCell<Option<i64>>,
    pub(crate) contacts: RefCell<Vec<User>>,

    // Callbacks
    pub(crate) on_auth_state: RefCell<Option<AuthCallback>>,
    pub(crate) on_contacts_loaded: RefCell<Option<ContactsCallback>>,
    pub(crate) on_chat_update: RefCell<Option<ChatCallback>>,
    pub(crate) on_new_message: RefCell<Option<MessageCallback>>,
    pub(crate) on_message_history: RefCell<Option<MessageHistoryCallback>>,
    pub(crate) on_connection_state: RefCell<Option<ConnectionCallback>>,
    pub(crate) on_read_outbox: RefCell<Option<ReadOutboxCallback>>,
    pub(crate) on_file_update: RefCell<Vec<FileUpdateCallback>>,
    pub(crate) on_sticker_sets: RefCell<Option<StickerSetsCallback>>,
    pub(crate) on_sticker_set: RefCell<Option<StickerSetCallback>>,
    pub(crate) on_stickers: RefCell<Option<StickersCallback>>,
    pub(crate) on_emojis: RefCell<Option<EmojisCallback>>,
    pub(crate) on_user_status: RefCell<Option<UserStatusCallback>>,
    pub(crate) on_chat_action: RefCell<Option<ChatActionCallback>>,
    pub(crate) on_messages_deleted: RefCell<Option<MessagesDeletedCallback>>,
    pub(crate) on_message_content: RefCell<Option<MessageContentCallback>>,
}

impl TelegramService {
    /// Creates a new Telegram service.
    pub fn new(
        api_id: i32,
        api_hash: String,
        database_directory: String,
        files_directory: String,
    ) -> Rc<Self> {
        let client: SharedClient = Rc::new(RefCell::new(TdClient::new()));
        let auth_handler = AuthHandler::new(
            Rc::clone(&client),
            api_id,
            api_hash.clone(),
            database_directory.clone(),
            files_directory.clone(),
        );

        Rc::new(Self {
            client,
            auth_handler,
            auth_state: RefCell::new(AuthState::WaitTdlibParameters),
            connection_state: RefCell::new(ConnectionState::Connecting),
            users: RefCell::new(HashMap::new()),
            chats: RefCell::new(HashMap::new()),
            messages: RefCell::new(HashMap::new()),
            current_user_id: RefCell::new(None),
            contacts: RefCell::new(Vec::new()),
            on_auth_state: RefCell::new(None),
            on_contacts_loaded: RefCell::new(None),
            on_chat_update: RefCell::new(None),
            on_new_message: RefCell::new(None),
            on_message_history: RefCell::new(None),
            on_connection_state: RefCell::new(None),
            on_read_outbox: RefCell::new(None),
            on_file_update: RefCell::new(Vec::new()),
            on_sticker_sets: RefCell::new(None),
            on_sticker_set: RefCell::new(None),
            on_stickers: RefCell::new(None),
            on_emojis: RefCell::new(None),
            on_user_status: RefCell::new(None),
            on_chat_action: RefCell::new(None),
            on_messages_deleted: RefCell::new(None),
            on_message_content: RefCell::new(None),
        })
    }

    // === Callback setters ===

    pub fn connect_auth_state(&self, callback: AuthCallback) {
        *self.on_auth_state.borrow_mut() = Some(callback);
    }

    pub fn connect_chat_update(&self, callback: ChatCallback) {
        *self.on_chat_update.borrow_mut() = Some(callback);
    }

    pub fn connect_new_message(&self, callback: MessageCallback) {
        *self.on_new_message.borrow_mut() = Some(callback);
    }

    pub fn connect_message_history(&self, callback: MessageHistoryCallback) {
        *self.on_message_history.borrow_mut() = Some(callback);
    }

    pub fn connect_connection_state(&self, callback: ConnectionCallback) {
        *self.on_connection_state.borrow_mut() = Some(callback);
    }

    pub fn connect_read_outbox(&self, callback: ReadOutboxCallback) {
        *self.on_read_outbox.borrow_mut() = Some(callback);
    }

    pub fn connect_file_update(&self, callback: FileUpdateCallback) {
        self.on_file_update.borrow_mut().push(callback);
    }

    pub fn connect_sticker_sets(&self, callback: StickerSetsCallback) {
        *self.on_sticker_sets.borrow_mut() = Some(callback);
    }

    pub fn connect_sticker_set(&self, callback: StickerSetCallback) {
        *self.on_sticker_set.borrow_mut() = Some(callback);
    }

    pub fn connect_stickers(&self, callback: StickersCallback) {
        *self.on_stickers.borrow_mut() = Some(callback);
    }

    pub fn connect_emojis(&self, callback: EmojisCallback) {
        *self.on_emojis.borrow_mut() = Some(callback);
    }

    pub fn connect_contacts_loaded(&self, callback: ContactsCallback) {
        *self.on_contacts_loaded.borrow_mut() = Some(callback);
    }

    pub fn connect_user_status(&self, callback: UserStatusCallback) {
        *self.on_user_status.borrow_mut() = Some(callback);
    }

    pub fn connect_chat_action(&self, callback: ChatActionCallback) {
        *self.on_chat_action.borrow_mut() = Some(callback);
    }

    pub fn connect_messages_deleted(&self, callback: MessagesDeletedCallback) {
        *self.on_messages_deleted.borrow_mut() = Some(callback);
    }

    pub fn connect_message_content(&self, callback: MessageContentCallback) {
        *self.on_message_content.borrow_mut() = Some(callback);
    }

    // === State getters ===

    pub fn auth_state(&self) -> AuthState {
        self.auth_state.borrow().clone()
    }

    pub fn connection_state(&self) -> ConnectionState {
        *self.connection_state.borrow()
    }

    // === Main loop ===

    /// Starts the update receive loop using GLib timeout.
    pub fn start_receive_loop(self: &Rc<Self>) {
        TdClient::execute(serde_json::json!({
            "@type": "setLogVerbosityLevel",
            "new_verbosity_level": 1
        }));

        self.client.borrow().send(serde_json::json!({
            "@type": "getOption",
            "name": "version"
        }));

        let service = Rc::clone(self);

        glib::timeout_add_local(std::time::Duration::from_millis(100), move || {
            while let Some(update) = TdClient::receive(0.0) {
                service.handle_update(update);
            }
            glib::ControlFlow::Continue
        });
    }
}
