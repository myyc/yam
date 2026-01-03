//! Raw FFI bindings to TDLib's JSON interface (libtdjson).
//!
//! These are the only 4 functions needed to interact with TDLib.
//! All communication happens via JSON strings.

#[cfg(has_tdlib)]
mod real {
    use std::os::raw::{c_char, c_double, c_int};

    #[link(name = "tdjson")]
    extern "C" {
        /// Creates a new TDLib client and returns its identifier.
        pub fn td_create_client_id() -> c_int;

        /// Sends a request to TDLib.
        pub fn td_send(client_id: c_int, request: *const c_char);

        /// Receives incoming updates and request responses.
        pub fn td_receive(timeout: c_double) -> *const c_char;

        /// Synchronously executes a TDLib request.
        pub fn td_execute(request: *const c_char) -> *const c_char;
    }
}

#[cfg(has_tdlib)]
pub use real::*;

// Stub implementations when TDLib is not available
#[cfg(not(has_tdlib))]
pub mod stub {
    use std::os::raw::{c_char, c_double, c_int};

    static mut NEXT_CLIENT_ID: c_int = 1;

    pub unsafe fn td_create_client_id() -> c_int {
        let id = NEXT_CLIENT_ID;
        NEXT_CLIENT_ID += 1;
        id
    }

    pub unsafe fn td_send(_client_id: c_int, _request: *const c_char) {
        // No-op without TDLib
    }

    pub unsafe fn td_receive(_timeout: c_double) -> *const c_char {
        std::ptr::null()
    }

    pub unsafe fn td_execute(_request: *const c_char) -> *const c_char {
        std::ptr::null()
    }
}

#[cfg(not(has_tdlib))]
pub use stub::*;
