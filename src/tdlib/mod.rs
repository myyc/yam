#![allow(dead_code)]
//! TDLib wrapper for Yam.
//!
//! This module provides a minimal, safe Rust interface to TDLib's JSON API.
//! All communication with Telegram happens through this module.
//!
//! # Architecture
//!
//! TDLib uses a simple JSON-based protocol:
//! - **Requests**: Send JSON objects with `@type` field
//! - **Responses**: Receive JSON objects, correlated by `@extra` field
//! - **Updates**: Receive unsolicited JSON objects (new messages, status changes, etc.)
//!
//! # Example
//!
//! ```ignore
//! use yam::tdlib::TdClient;
//! use serde_json::json;
//!
//! // Create a client
//! let client = TdClient::new();
//!
//! // Send a request
//! client.send(json!({
//!     "@type": "setTdlibParameters",
//!     "database_directory": "tdlib_data",
//!     "api_id": 12345,
//!     "api_hash": "your_api_hash"
//! }));
//!
//! // Receive updates in a loop
//! loop {
//!     if let Some(update) = TdClient::receive(1.0) {
//!         match update["@type"].as_str() {
//!             Some("updateAuthorizationState") => { /* handle auth */ }
//!             Some("updateNewMessage") => { /* handle message */ }
//!             _ => {}
//!         }
//!     }
//! }
//! ```

mod ffi;
mod client;

pub use client::{TdClient, get_type, get_extra, get_client_id};

/// Returns true if TDLib is available (compiled with libtdjson).
#[cfg(has_tdlib)]
pub const fn is_available() -> bool {
    true
}

#[cfg(not(has_tdlib))]
pub const fn is_available() -> bool {
    false
}
