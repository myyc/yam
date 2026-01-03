//! Callback type definitions for TelegramService.

use super::types::*;

/// Callback type for authorization state changes.
pub type AuthCallback = Box<dyn Fn(AuthState)>;

/// Callback type for new/updated chats.
pub type ChatCallback = Box<dyn Fn(Chat)>;

/// Callback type for new messages.
pub type MessageCallback = Box<dyn Fn(Message)>;

/// Callback type for message history (chat_id, messages).
pub type MessageHistoryCallback = Box<dyn Fn(i64, Vec<Message>)>;

/// Callback type for connection state changes.
pub type ConnectionCallback = Box<dyn Fn(ConnectionState)>;

/// Callback type for outbox read updates (chat_id, last_read_message_id).
pub type ReadOutboxCallback = Box<dyn Fn(i64, i64)>;

/// Callback type for file download updates (file_id, local_path when complete).
pub type FileUpdateCallback = Box<dyn Fn(i32, Option<String>)>;

/// Callback type for installed sticker sets.
pub type StickerSetsCallback = Box<dyn Fn(Vec<StickerSetInfo>)>;

/// Callback type for a single sticker set with all stickers.
pub type StickerSetCallback = Box<dyn Fn(StickerSet)>;

/// Callback type for stickers list (recent stickers, search results).
pub type StickersCallback = Box<dyn Fn(Vec<Sticker>)>;

/// Callback type for emoji search results.
pub type EmojisCallback = Box<dyn Fn(Vec<String>)>;

/// Callback type for contacts loaded.
pub type ContactsCallback = Box<dyn Fn(Vec<User>)>;

/// Callback type for user status updates (user_id, new_status).
pub type UserStatusCallback = Box<dyn Fn(i64, UserStatus)>;

/// Callback type for chat actions/typing (chat_id, user_id, action or None for cancel).
pub type ChatActionCallback = Box<dyn Fn(i64, i64, Option<ChatAction>)>;

/// Callback type for deleted messages (chat_id, message_ids).
pub type MessagesDeletedCallback = Box<dyn Fn(i64, Vec<i64>)>;

/// Callback type for message content updates (chat_id, message_id, new_content).
pub type MessageContentCallback = Box<dyn Fn(i64, i64, MessageContent)>;
