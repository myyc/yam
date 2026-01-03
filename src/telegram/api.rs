//! Public API methods for TelegramService.

use serde_json::json;

use super::types::*;
use super::TelegramService;

impl TelegramService {
    // === Authentication ===

    /// Sends the phone number for login.
    pub fn send_phone_number(&self, phone: &str) {
        self.auth_handler.send_phone_number(phone);
    }

    /// Sends the verification code.
    pub fn send_code(&self, code: &str) {
        self.auth_handler.send_code(code);
    }

    /// Sends the 2FA password.
    pub fn send_password(&self, password: &str) {
        self.auth_handler.send_password(password);
    }

    /// Logs out.
    pub fn log_out(&self) {
        self.auth_handler.log_out();
    }

    // === Chats ===

    /// Gets the chat list.
    pub fn load_chats(&self, limit: i32) {
        self.client.borrow().send(json!({
            "@type": "loadChats",
            "chat_list": { "@type": "chatListMain" },
            "limit": limit
        }));
    }

    /// Opens a chat (tells TDLib we're viewing it, triggers message fetching).
    pub fn open_chat(&self, chat_id: i64) {
        self.client.borrow().send(json!({
            "@type": "openChat",
            "chat_id": chat_id
        }));
    }

    /// Closes a chat (tells TDLib we're done viewing it).
    pub fn close_chat(&self, chat_id: i64) {
        self.client.borrow().send(json!({
            "@type": "closeChat",
            "chat_id": chat_id
        }));
    }

    /// Gets a cached chat by ID.
    pub fn get_chat(&self, chat_id: i64) -> Option<Chat> {
        self.chats.borrow().get(&chat_id).cloned()
    }

    /// Gets all cached chats.
    pub fn get_all_chats(&self) -> Vec<Chat> {
        self.chats.borrow().values().cloned().collect()
    }

    // === Messages ===

    /// Gets a cached message by chat_id and message_id.
    pub fn get_cached_message(&self, chat_id: i64, message_id: i64) -> Option<Message> {
        self.messages.borrow().get(&(chat_id, message_id)).cloned()
    }

    /// Gets all cached messages for a chat.
    pub fn get_cached_messages(&self, chat_id: i64) -> Vec<Message> {
        self.messages.borrow()
            .iter()
            .filter(|((cid, _), _)| *cid == chat_id)
            .map(|(_, msg)| msg.clone())
            .collect()
    }

    /// Pre-fetches messages for a chat if not already cached.
    pub fn prefetch_chat_history(&self, _chat_id: i64) {
        // Disabled: flooding TDLib with hundreds of getChatHistory requests on startup
        // causes TDLib to return only 1 message per request. Better to load on-demand.
    }

    /// Gets messages from a chat (from network).
    pub fn get_chat_history(&self, chat_id: i64, from_message_id: i64, limit: i32) {
        self.client.borrow().send(json!({
            "@type": "getChatHistory",
            "chat_id": chat_id,
            "from_message_id": from_message_id,
            "offset": 0,
            "limit": limit,
            "only_local": false
        }));
    }

    /// Sends a text message.
    pub fn send_message(&self, chat_id: i64, text: &str, reply_to: Option<i64>) {
        let mut request = json!({
            "@type": "sendMessage",
            "chat_id": chat_id,
            "input_message_content": {
                "@type": "inputMessageText",
                "text": {
                    "@type": "formattedText",
                    "text": text
                }
            }
        });

        if let Some(reply_id) = reply_to {
            request["reply_to"] = json!({
                "@type": "inputMessageReplyToMessage",
                "message_id": reply_id
            });
        }

        self.client.borrow().send(request);
    }

    /// Marks messages as read (viewed).
    pub fn view_messages(&self, chat_id: i64, message_ids: &[i64]) {
        if message_ids.is_empty() {
            return;
        }
        self.client.borrow().send(json!({
            "@type": "viewMessages",
            "chat_id": chat_id,
            "message_ids": message_ids,
            "force_read": true
        }));
    }

    /// Deletes messages.
    pub fn delete_messages(&self, chat_id: i64, message_ids: &[i64], revoke: bool) {
        if message_ids.is_empty() {
            return;
        }
        self.client.borrow().send(json!({
            "@type": "deleteMessages",
            "chat_id": chat_id,
            "message_ids": message_ids,
            "revoke": revoke
        }));
    }

    /// Edits the text of a message.
    pub fn edit_message_text(&self, chat_id: i64, message_id: i64, text: &str) {
        self.client.borrow().send(json!({
            "@type": "editMessageText",
            "chat_id": chat_id,
            "message_id": message_id,
            "input_message_content": {
                "@type": "inputMessageText",
                "text": {
                    "@type": "formattedText",
                    "text": text
                }
            }
        }));
    }

    /// Forwards messages to another chat.
    pub fn forward_messages(&self, from_chat_id: i64, to_chat_id: i64, message_ids: &[i64]) {
        if message_ids.is_empty() {
            return;
        }
        self.client.borrow().send(json!({
            "@type": "forwardMessages",
            "chat_id": to_chat_id,
            "from_chat_id": from_chat_id,
            "message_ids": message_ids,
            "send_copy": false,
            "remove_caption": false
        }));
    }

    // === Files ===

    /// Downloads a file by ID.
    pub fn download_file(&self, file_id: i32, priority: i32) {
        self.client.borrow().send(json!({
            "@type": "downloadFile",
            "file_id": file_id,
            "priority": priority,
            "offset": 0,
            "limit": 0,
            "synchronous": false
        }));
    }

    /// Sends a photo message (compressed).
    pub fn send_photo(&self, chat_id: i64, path: &str, caption: &str, reply_to: Option<i64>) {
        let mut request = json!({
            "@type": "sendMessage",
            "chat_id": chat_id,
            "input_message_content": {
                "@type": "inputMessagePhoto",
                "photo": {
                    "@type": "inputFileLocal",
                    "path": path
                },
                "caption": {
                    "@type": "formattedText",
                    "text": caption
                }
            }
        });

        if let Some(reply_id) = reply_to {
            request["reply_to"] = json!({
                "@type": "inputMessageReplyToMessage",
                "message_id": reply_id
            });
        }

        self.client.borrow().send(request);
    }

    /// Sends a document (uncompressed file).
    pub fn send_document(&self, chat_id: i64, path: &str, caption: &str, reply_to: Option<i64>) {
        let mut request = json!({
            "@type": "sendMessage",
            "chat_id": chat_id,
            "input_message_content": {
                "@type": "inputMessageDocument",
                "document": {
                    "@type": "inputFileLocal",
                    "path": path
                },
                "caption": {
                    "@type": "formattedText",
                    "text": caption
                }
            }
        });

        if let Some(reply_id) = reply_to {
            request["reply_to"] = json!({
                "@type": "inputMessageReplyToMessage",
                "message_id": reply_id
            });
        }

        self.client.borrow().send(request);
    }

    /// Sends multiple photos as an album.
    pub fn send_photo_album(&self, chat_id: i64, paths: &[String], caption: &str) {
        let contents: Vec<_> = paths.iter().enumerate().map(|(i, path)| {
            // Only first photo gets the caption
            let cap = if i == 0 { caption } else { "" };
            json!({
                "@type": "inputMessagePhoto",
                "photo": {
                    "@type": "inputFileLocal",
                    "path": path
                },
                "caption": {
                    "@type": "formattedText",
                    "text": cap
                }
            })
        }).collect();

        self.client.borrow().send(json!({
            "@type": "sendMessageAlbum",
            "chat_id": chat_id,
            "input_message_contents": contents
        }));
    }

    /// Sends multiple documents as an album.
    pub fn send_document_album(&self, chat_id: i64, paths: &[String], caption: &str) {
        let contents: Vec<_> = paths.iter().enumerate().map(|(i, path)| {
            let cap = if i == 0 { caption } else { "" };
            json!({
                "@type": "inputMessageDocument",
                "document": {
                    "@type": "inputFileLocal",
                    "path": path
                },
                "caption": {
                    "@type": "formattedText",
                    "text": cap
                }
            })
        }).collect();

        self.client.borrow().send(json!({
            "@type": "sendMessageAlbum",
            "chat_id": chat_id,
            "input_message_contents": contents
        }));
    }

    // === Users & Contacts ===

    /// Gets a cached user by ID.
    pub fn get_user(&self, user_id: i64) -> Option<User> {
        self.users.borrow().get(&user_id).cloned()
    }

    /// Requests the current user info from TDLib.
    pub fn load_me(&self) {
        self.client.borrow().send(json!({
            "@type": "getMe"
        }));
    }

    /// Requests contacts from TDLib.
    pub fn load_contacts(&self) {
        self.client.borrow().send(json!({
            "@type": "getContacts"
        }));
    }

    /// Gets the current user (if loaded).
    pub fn get_current_user(&self) -> Option<User> {
        self.current_user_id.borrow()
            .and_then(|id| self.users.borrow().get(&id).cloned())
    }

    /// Gets the current user ID.
    pub fn get_current_user_id(&self) -> Option<i64> {
        *self.current_user_id.borrow()
    }

    /// Checks if a chat is "Saved Messages" (chat with yourself).
    pub fn is_saved_messages(&self, chat: &Chat) -> bool {
        if let ChatKind::Private { user_id } = chat.kind {
            if let Some(my_id) = *self.current_user_id.borrow() {
                return user_id == my_id;
            }
        }
        false
    }

    /// Gets cached contacts.
    pub fn get_cached_contacts(&self) -> Vec<User> {
        self.contacts.borrow().clone()
    }

    /// Creates a private chat with a user.
    pub fn create_private_chat(&self, user_id: i64) {
        self.client.borrow().send(json!({
            "@type": "createPrivateChat",
            "user_id": user_id,
            "force": false
        }));
    }

    /// Toggles mute for a chat.
    pub fn set_chat_muted(&self, chat_id: i64, muted: bool) {
        // mute_for: 0 = unmuted, large number = muted indefinitely
        let mute_for = if muted { 2147483647 } else { 0 };
        self.client.borrow().send(json!({
            "@type": "setChatNotificationSettings",
            "chat_id": chat_id,
            "notification_settings": {
                "@type": "chatNotificationSettings",
                "use_default_mute_for": false,
                "mute_for": mute_for
            }
        }));
    }

    // === Stickers ===

    /// Gets the list of installed sticker sets.
    pub fn get_installed_sticker_sets(&self) {
        self.client.borrow().send(json!({
            "@type": "getInstalledStickerSets",
            "sticker_type": { "@type": "stickerTypeRegular" }
        }));
    }

    /// Gets a specific sticker set by ID.
    pub fn get_sticker_set(&self, set_id: i64) {
        self.client.borrow().send(json!({
            "@type": "getStickerSet",
            "set_id": set_id
        }));
    }

    /// Gets recent stickers.
    pub fn get_recent_stickers(&self) {
        self.client.borrow().send(json!({
            "@type": "getRecentStickers",
            "is_attached": false
        }));
    }

    /// Searches for stickers by emoji.
    pub fn search_stickers(&self, emoji: &str, limit: i32) {
        self.client.borrow().send(json!({
            "@type": "searchStickers",
            "sticker_type": { "@type": "stickerTypeRegular" },
            "emojis": emoji,
            "limit": limit
        }));
    }

    /// Searches for emojis by text query.
    pub fn search_emojis(&self, text: &str) {
        self.client.borrow().send(json!({
            "@type": "searchEmojis",
            "text": text,
            "input_language_codes": ["en"]
        }));
    }

    /// Sends a sticker message.
    pub fn send_sticker(&self, chat_id: i64, sticker_file_id: i32, reply_to: Option<i64>) {
        let mut request = json!({
            "@type": "sendMessage",
            "chat_id": chat_id,
            "input_message_content": {
                "@type": "inputMessageSticker",
                "sticker": {
                    "@type": "inputFileId",
                    "id": sticker_file_id
                },
                "width": 0,
                "height": 0
            }
        });

        if let Some(reply_id) = reply_to {
            request["reply_to"] = json!({
                "@type": "inputMessageReplyToMessage",
                "message_id": reply_id
            });
        }

        self.client.borrow().send(request);
    }
}
