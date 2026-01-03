//! Simple state persistence for app settings.

use gtk::glib;
use std::fs;
use std::path::PathBuf;

fn state_file() -> PathBuf {
    glib::user_data_dir().join("yam").join("state.json")
}

/// Saves the last opened chat ID.
pub fn save_last_chat(chat_id: i64) {
    let path = state_file();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).ok();
    }
    let json = serde_json::json!({ "last_chat_id": chat_id });
    fs::write(path, json.to_string()).ok();
}

/// Loads the last opened chat ID.
pub fn load_last_chat() -> Option<i64> {
    let path = state_file();
    let content = fs::read_to_string(path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&content).ok()?;
    value.get("last_chat_id")?.as_i64()
}
