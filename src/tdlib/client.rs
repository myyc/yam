//! Safe Rust wrapper around TDLib's JSON interface.

use serde_json::Value;
use std::ffi::{CStr, CString};

use super::ffi;

/// A TDLib client instance.
///
/// Each client represents a separate Telegram connection.
/// All communication is via JSON - requests are sent as JSON objects,
/// responses and updates are received as JSON objects.
pub struct TdClient {
    client_id: i32,
}

impl TdClient {
    /// Creates a new TDLib client.
    ///
    /// The client starts in an uninitialized state. You must handle
    /// the authorization flow by responding to `updateAuthorizationState` updates.
    pub fn new() -> Self {
        let client_id = unsafe { ffi::td_create_client_id() };
        Self { client_id }
    }

    /// Returns the client ID.
    pub fn id(&self) -> i32 {
        self.client_id
    }

    /// Sends a request to TDLib asynchronously.
    ///
    /// The request must be a JSON object with at least a `@type` field.
    /// Optionally include `@extra` to correlate responses with requests.
    ///
    /// # Example
    /// ```ignore
    /// client.send(json!({
    ///     "@type": "getOption",
    ///     "name": "version",
    ///     "@extra": "my-request-id"
    /// }));
    /// ```
    pub fn send(&self, request: Value) {
        let json = request.to_string();
        if let Ok(c_str) = CString::new(json) {
            unsafe {
                ffi::td_send(self.client_id, c_str.as_ptr());
            }
        }
    }

    /// Receives incoming updates and responses from TDLib.
    ///
    /// Blocks for up to `timeout` seconds waiting for data.
    /// Returns `None` if no updates are available within the timeout.
    ///
    /// **Important**: This function is NOT thread-safe. Only call it
    /// from one thread at a time.
    ///
    /// The returned JSON will have a `@client_id` field indicating
    /// which client the update is for (useful for multi-client setups).
    pub fn receive(timeout: f64) -> Option<Value> {
        unsafe {
            let ptr = ffi::td_receive(timeout);
            if ptr.is_null() {
                return None;
            }
            let json_str = CStr::from_ptr(ptr).to_string_lossy();
            serde_json::from_str(&json_str).ok()
        }
    }

    /// Synchronously executes a TDLib request.
    ///
    /// Only works for requests that are marked as "Can be called synchronously"
    /// in the TDLib documentation. These are typically local operations like
    /// `getOption` for version info, JSON parsing, etc.
    ///
    /// # Example
    /// ```ignore
    /// let version = TdClient::execute(json!({
    ///     "@type": "getOption",
    ///     "name": "version"
    /// }));
    /// ```
    pub fn execute(request: Value) -> Option<Value> {
        let json = request.to_string();
        let c_str = CString::new(json).ok()?;
        unsafe {
            let ptr = ffi::td_execute(c_str.as_ptr());
            if ptr.is_null() {
                return None;
            }
            let json_str = CStr::from_ptr(ptr).to_string_lossy();
            serde_json::from_str(&json_str).ok()
        }
    }
}

impl Default for TdClient {
    fn default() -> Self {
        Self::new()
    }
}

/// Helper to extract the `@type` field from a TDLib response.
pub fn get_type(value: &Value) -> Option<&str> {
    value.get("@type")?.as_str()
}

/// Helper to extract the `@extra` field from a TDLib response.
pub fn get_extra(value: &Value) -> Option<&str> {
    value.get("@extra")?.as_str()
}

/// Helper to extract the `@client_id` field from a TDLib response.
pub fn get_client_id(value: &Value) -> Option<i64> {
    value.get("@client_id")?.as_i64()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_get_tdlib_version() {
        let response = TdClient::execute(json!({
            "@type": "getOption",
            "name": "version"
        }));

        if let Some(resp) = response {
            println!("TDLib response: {}", resp);
            assert_eq!(get_type(&resp), Some("optionValueString"));
            let version = resp.get("value").and_then(|v| v.as_str());
            println!("TDLib version: {:?}", version);
        } else {
            println!("TDLib not available (this is expected if libtdjson is not installed)");
        }
    }
}
