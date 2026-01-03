//! Update handlers for TDLib events.

use serde_json::Value;

use crate::tdlib::get_type;
use super::types::*;
use super::TelegramService;

impl TelegramService {
    /// Handles an incoming TDLib update.
    pub(super) fn handle_update(&self, update: Value) {
        let update_type = match get_type(&update) {
            Some(t) => t,
            None => return,
        };

        match update_type {
            "updateAuthorizationState" => self.handle_auth_update(&update),
            "updateConnectionState" => self.handle_connection_update(&update),
            "updateUser" => self.handle_user_update(&update),
            "updateNewChat" => self.handle_new_chat(&update),
            "updateChatLastMessage" => self.handle_chat_last_message(&update),
            "updateChatReadInbox" => self.handle_chat_read_inbox(&update),
            "updateChatReadOutbox" => self.handle_chat_read_outbox(&update),
            "updateNewMessage" => self.handle_new_message(&update),
            "updateMessageSendSucceeded" => self.handle_message_send_succeeded(&update),
            "updateMessageSendFailed" => self.handle_message_send_failed(&update),
            "updateDeleteMessages" => self.handle_delete_messages(&update),
            "updateMessageContent" => self.handle_message_content_update(&update),
            "updateChatPosition" => self.handle_chat_position(&update),
            "updateChatNotificationSettings" => self.handle_chat_notification_settings(&update),
            "updateUserStatus" => self.handle_user_status(&update),
            "updateChatAction" => self.handle_chat_action(&update),
            "updateFile" => self.handle_file_update(&update),
            "messages" => self.handle_messages_response(&update),
            "user" => self.handle_user_response(&update),
            "users" => self.handle_users_response(&update),
            "chat" => self.handle_chat_response(&update),
            "stickerSets" => self.handle_sticker_sets_response(&update),
            "stickerSet" => self.handle_sticker_set_response(&update),
            "stickers" => self.handle_stickers_response(&update),
            "emojis" => self.handle_emojis_response(&update),
            "error" => self.handle_error(&update),
            _ => {}
        }
    }

    pub(super) fn handle_auth_update(&self, update: &Value) {
        if let Some(state) = super::auth::AuthHandler::parse_auth_state(update) {
            if state == AuthState::WaitTdlibParameters {
                self.auth_handler.send_tdlib_parameters();
            }

            *self.auth_state.borrow_mut() = state.clone();

            // Take callback out to avoid holding borrow during callback execution
            // (callback may call connect_auth_state which needs borrow_mut)
            let callback = self.on_auth_state.borrow_mut().take();
            if let Some(cb) = callback {
                cb(state.clone());
                // Only restore if nothing else set a new callback during execution
                if self.on_auth_state.borrow().is_none() {
                    *self.on_auth_state.borrow_mut() = Some(cb);
                }
            }
        }
    }

    pub(super) fn handle_connection_update(&self, update: &Value) {
        let state_obj = match update.get("state") {
            Some(s) => s,
            None => return,
        };

        let state_type = match get_type(state_obj) {
            Some(t) => t,
            None => return,
        };

        let state = match state_type {
            "connectionStateWaitingForNetwork" => ConnectionState::WaitingForNetwork,
            "connectionStateConnectingToProxy" => ConnectionState::ConnectingToProxy,
            "connectionStateConnecting" => ConnectionState::Connecting,
            "connectionStateUpdating" => ConnectionState::Updating,
            "connectionStateReady" => ConnectionState::Ready,
            _ => return,
        };

        *self.connection_state.borrow_mut() = state;

        if let Some(callback) = self.on_connection_state.borrow().as_ref() {
            callback(state);
        }
    }

    pub(super) fn handle_user_update(&self, update: &Value) {
        if let Some(user) = update.get("user") {
            if let Some(parsed) = Self::parse_user(user) {
                self.users.borrow_mut().insert(parsed.id, parsed);
            }
        }
    }

    pub(super) fn handle_new_chat(&self, update: &Value) {
        if let Some(chat) = update.get("chat") {
            if let Some(parsed) = self.parse_chat(chat) {
                let chat_clone = parsed.clone();
                self.chats.borrow_mut().insert(parsed.id, parsed);

                // Only notify UI for chats in the main chat list
                // (filters out comment threads, etc.)
                if chat_clone.is_in_chat_list {
                    if let Some(callback) = self.on_chat_update.borrow().as_ref() {
                        callback(chat_clone);
                    }
                }
            }
        }
    }

    pub(super) fn handle_chat_last_message(&self, update: &Value) {
        let chat_id = update.get("chat_id").and_then(|v| v.as_i64()).unwrap_or(0);
        let parsed_msg = update.get("last_message").and_then(|msg| self.parse_message(msg));

        let chat_clone = {
            let mut chats = self.chats.borrow_mut();
            if let Some(chat) = chats.get_mut(&chat_id) {
                chat.last_message = parsed_msg;
                Some(chat.clone())
            } else {
                None
            }
        };

        if let Some(chat) = chat_clone {
            // Only notify UI for chats in the main chat list
            if chat.is_in_chat_list {
                if let Some(callback) = self.on_chat_update.borrow().as_ref() {
                    callback(chat);
                }
            }
        }
    }

    pub(super) fn handle_chat_position(&self, update: &Value) {
        let chat_id = update.get("chat_id").and_then(|v| v.as_i64()).unwrap_or(0);
        let position = update.get("position");

        let is_main = position
            .and_then(|p| p.get("list"))
            .and_then(|l| l.get("@type"))
            .and_then(|t| t.as_str())
            .map(|t| t == "chatListMain")
            .unwrap_or(false);  // Default to false, not true

        // Check if position order > 0 (chat is in list) or == 0 (removed from list)
        let order = position
            .and_then(|p| p.get("order"))
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(0);

        let is_in_list = is_main && order > 0;

        let is_pinned = position
            .and_then(|p| p.get("is_pinned"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let chat_clone = {
            let mut chats = self.chats.borrow_mut();
            if let Some(chat) = chats.get_mut(&chat_id) {
                chat.is_pinned = is_pinned;
                chat.is_in_chat_list = is_in_list;
                Some(chat.clone())
            } else {
                None
            }
        };

        if let Some(chat) = chat_clone {
            // Only notify UI for chats in the main chat list
            if chat.is_in_chat_list {
                if let Some(callback) = self.on_chat_update.borrow().as_ref() {
                    callback(chat);
                }
            }
        }
    }

    pub(super) fn handle_chat_notification_settings(&self, update: &Value) {
        let chat_id = update.get("chat_id").and_then(|v| v.as_i64()).unwrap_or(0);
        let is_muted = update.get("notification_settings")
            .and_then(|ns| ns.get("mute_for"))
            .and_then(|v| v.as_i64())
            .map(|mute_for| mute_for > 0)
            .unwrap_or(false);

        let chat_clone = {
            let mut chats = self.chats.borrow_mut();
            if let Some(chat) = chats.get_mut(&chat_id) {
                chat.is_muted = is_muted;
                Some(chat.clone())
            } else {
                None
            }
        };

        if let Some(chat) = chat_clone {
            // Only notify UI for chats in the main chat list
            if chat.is_in_chat_list {
                if let Some(callback) = self.on_chat_update.borrow().as_ref() {
                    callback(chat);
                }
            }
        }
    }

    pub(super) fn handle_user_status(&self, update: &Value) {
        let user_id = update.get("user_id").and_then(|v| v.as_i64()).unwrap_or(0);
        let status = update.get("status")
            .map(Self::parse_user_status)
            .unwrap_or_default();

        // Update cached user
        if let Some(user) = self.users.borrow_mut().get_mut(&user_id) {
            user.status = status;
        }

        // Notify callback
        if let Some(callback) = self.on_user_status.borrow().as_ref() {
            callback(user_id, status);
        }
    }

    pub(super) fn handle_chat_action(&self, update: &Value) {
        let chat_id = update.get("chat_id").and_then(|v| v.as_i64()).unwrap_or(0);
        let sender = update.get("sender_id");
        let user_id = sender
            .and_then(|s| s.get("user_id"))
            .and_then(|v| v.as_i64())
            .unwrap_or(0);

        let action = update.get("action").and_then(Self::parse_chat_action);

        if let Some(callback) = self.on_chat_action.borrow().as_ref() {
            callback(chat_id, user_id, action);
        }
    }

    pub(super) fn handle_chat_read_inbox(&self, update: &Value) {
        let chat_id = update.get("chat_id").and_then(|v| v.as_i64()).unwrap_or(0);
        let unread = update.get("unread_count").and_then(|v| v.as_i64()).unwrap_or(0) as i32;

        let chat_clone = {
            let mut chats = self.chats.borrow_mut();
            if let Some(chat) = chats.get_mut(&chat_id) {
                chat.unread_count = unread;
                Some(chat.clone())
            } else {
                None
            }
        };

        if let Some(chat) = chat_clone {
            if let Some(callback) = self.on_chat_update.borrow().as_ref() {
                callback(chat);
            }
        }
    }

    pub(super) fn handle_chat_read_outbox(&self, update: &Value) {
        let chat_id = update.get("chat_id").and_then(|v| v.as_i64()).unwrap_or(0);
        let last_read_id = update.get("last_read_outbox_message_id").and_then(|v| v.as_i64()).unwrap_or(0);

        if chat_id != 0 && last_read_id != 0 {
            // Update cached chat
            if let Some(chat) = self.chats.borrow_mut().get_mut(&chat_id) {
                chat.last_read_outbox_message_id = last_read_id;
            }

            if let Some(callback) = self.on_read_outbox.borrow().as_ref() {
                callback(chat_id, last_read_id);
            }
        }
    }

    pub(super) fn handle_new_message(&self, update: &Value) {
        if let Some(msg) = update.get("message") {
            if let Some(parsed) = self.parse_message(msg) {
                self.messages.borrow_mut().insert((parsed.chat_id, parsed.id), parsed.clone());
                if let Some(callback) = self.on_new_message.borrow().as_ref() {
                    callback(parsed);
                }
            }
        }
    }

    pub(super) fn handle_message_send_succeeded(&self, update: &Value) {
        if let Some(msg) = update.get("message") {
            if let Some(mut parsed) = self.parse_message(msg) {
                parsed.status = MessageStatus::Sent;
                parsed.replaces_message_id = update.get("old_message_id").and_then(|v| v.as_i64());
                if let Some(callback) = self.on_new_message.borrow().as_ref() {
                    callback(parsed);
                }
            }
        }
    }

    pub(super) fn handle_message_send_failed(&self, update: &Value) {
        if let Some(msg) = update.get("message") {
            if let Some(mut parsed) = self.parse_message(msg) {
                parsed.status = MessageStatus::Failed;
                if let Some(callback) = self.on_new_message.borrow().as_ref() {
                    callback(parsed);
                }
            }
        }
    }

    pub(super) fn handle_delete_messages(&self, update: &Value) {
        let chat_id = update.get("chat_id").and_then(|v| v.as_i64()).unwrap_or(0);
        let message_ids: Vec<i64> = update.get("message_ids")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(|v| v.as_i64()).collect())
            .unwrap_or_default();

        // Only process if from_cache is false (permanent deletion, not just cache cleanup)
        let from_cache = update.get("from_cache").and_then(|v| v.as_bool()).unwrap_or(false);
        if from_cache {
            return;
        }

        if chat_id == 0 || message_ids.is_empty() {
            return;
        }

        // Remove from local cache
        {
            let mut messages = self.messages.borrow_mut();
            for msg_id in &message_ids {
                messages.remove(&(chat_id, *msg_id));
            }
        }

        // Notify UI
        if let Some(callback) = self.on_messages_deleted.borrow().as_ref() {
            callback(chat_id, message_ids);
        }
    }

    pub(super) fn handle_message_content_update(&self, update: &Value) {
        let chat_id = update.get("chat_id").and_then(|v| v.as_i64()).unwrap_or(0);
        let message_id = update.get("message_id").and_then(|v| v.as_i64()).unwrap_or(0);

        if chat_id == 0 || message_id == 0 {
            return;
        }

        // Parse the new content
        let new_content = match update.get("new_content") {
            Some(content) => {
                let content_type = get_type(content).unwrap_or("");
                match self.parse_message_content(content, content_type) {
                    Some(c) => c,
                    None => return,
                }
            }
            None => return,
        };

        // Update the cached message if present
        {
            let mut messages = self.messages.borrow_mut();
            if let Some(msg) = messages.get_mut(&(chat_id, message_id)) {
                msg.content = new_content.clone();
            }
        }

        // Always notify UI with the new content (ChatView maintains its own cache)
        if let Some(callback) = self.on_message_content.borrow().as_ref() {
            callback(chat_id, message_id, new_content);
        }
    }

    pub(super) fn handle_file_update(&self, update: &Value) {
        if let Some(file) = update.get("file") {
            let file_id = file.get("id").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            if file_id == 0 {
                return;
            }

            let local = file.get("local");
            let is_complete = local
                .and_then(|l| l.get("is_downloading_completed"))
                .and_then(|v| v.as_bool())
                .unwrap_or(false);

            let local_path = if is_complete {
                local.and_then(|l| l.get("path")).and_then(|p| p.as_str()).map(|s| s.to_string())
            } else {
                None
            };

            // Only process completed downloads
            if is_complete {
                let callbacks = self.on_file_update.borrow();
                for callback in callbacks.iter() {
                    callback(file_id, local_path.clone());
                }
            }
        }
    }

    pub(super) fn handle_messages_response(&self, response: &Value) {
        let mut messages = response.get("messages")
            .and_then(|m| m.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|msg| self.parse_message(msg))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        {
            let mut cache = self.messages.borrow_mut();
            for msg in &messages {
                cache.insert((msg.chat_id, msg.id), msg.clone());
            }
        }

        {
            let cache = self.messages.borrow();
            for msg in &mut messages {
                if let Some(ref mut reply_info) = msg.reply_info {
                    if let Some(replied_msg) = cache.get(&(msg.chat_id, reply_info.message_id)) {
                        reply_info.sender_name = replied_msg.sender_name.clone();
                        reply_info.content_preview = replied_msg.content.preview();
                    }
                }
            }
        }

        // Use the message's actual chat_id - never trust pending_history_chat_id
        // as it can be overwritten by rapid chat switching (race condition)
        let chat_id = messages.first().map(|m| m.chat_id).unwrap_or(0);

        if let Some(callback) = self.on_message_history.borrow().as_ref() {
            callback(chat_id, messages);
        }
    }

    pub(super) fn handle_user_response(&self, response: &Value) {
        if let Some(user) = Self::parse_user(response) {
            let user_id = user.id;
            self.users.borrow_mut().insert(user_id, user);
            *self.current_user_id.borrow_mut() = Some(user_id);
        }
    }

    pub(super) fn handle_users_response(&self, response: &Value) {
        let user_ids = response.get("user_ids")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_i64())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        let contacts: Vec<User> = {
            let users = self.users.borrow();
            user_ids.iter()
                .filter_map(|id| users.get(id).cloned())
                .collect()
        };

        *self.contacts.borrow_mut() = contacts.clone();

        if let Some(callback) = self.on_contacts_loaded.borrow().as_ref() {
            callback(contacts);
        }
    }

    pub(super) fn handle_chat_response(&self, response: &Value) {
        if let Some(parsed) = self.parse_chat(response) {
            let chat_clone = parsed.clone();
            self.chats.borrow_mut().insert(parsed.id, parsed);

            if let Some(callback) = self.on_chat_update.borrow().as_ref() {
                callback(chat_clone);
            }
        }
    }

    pub(super) fn handle_sticker_sets_response(&self, response: &Value) {
        let sets = response.get("sets")
            .and_then(|s| s.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|set| Self::parse_sticker_set_info(set))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        if let Some(callback) = self.on_sticker_sets.borrow().as_ref() {
            callback(sets);
        }
    }

    pub(super) fn handle_sticker_set_response(&self, response: &Value) {
        if let Some(set) = Self::parse_sticker_set(response) {
            if let Some(callback) = self.on_sticker_set.borrow().as_ref() {
                callback(set);
            }
        }
    }

    pub(super) fn handle_stickers_response(&self, response: &Value) {
        let stickers = response.get("stickers")
            .and_then(|s| s.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|sticker| Self::parse_sticker(sticker))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        if let Some(callback) = self.on_stickers.borrow().as_ref() {
            callback(stickers);
        }
    }

    pub(super) fn handle_emojis_response(&self, response: &Value) {
        let emojis = response.get("emojis")
            .and_then(|e| e.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|emoji| emoji.as_str().map(|s| s.to_string()))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        if let Some(callback) = self.on_emojis.borrow().as_ref() {
            callback(emojis);
        }
    }

    pub(super) fn handle_error(&self, update: &Value) {
        let code = update.get("code").and_then(|v| v.as_i64()).unwrap_or(0);
        let message = update.get("message").and_then(|v| v.as_str()).unwrap_or("Unknown error");
        eprintln!("TDLib error {}: {}", code, message);
    }
}
