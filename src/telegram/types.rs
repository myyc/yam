//! App-specific types for Telegram entities.
//!
//! These types provide a clean interface for the UI layer,
//! abstracting away the raw TDLib JSON responses.

use gtk::glib;
use serde::{Deserialize, Serialize};

/// User online status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum UserStatus {
    #[default]
    Unknown,
    Online,
    Offline { last_seen: i64 },
    Recently,
    LastWeek,
    LastMonth,
}

impl UserStatus {
    /// Returns a human-readable status string.
    pub fn display_text(&self) -> String {
        match self {
            UserStatus::Unknown => String::new(),
            UserStatus::Online => "online".to_string(),
            UserStatus::Recently => "last seen recently".to_string(),
            UserStatus::LastWeek => "last seen within a week".to_string(),
            UserStatus::LastMonth => "last seen within a month".to_string(),
            UserStatus::Offline { last_seen } => {
                format_last_seen(*last_seen)
            }
        }
    }

    pub fn is_online(&self) -> bool {
        matches!(self, UserStatus::Online)
    }
}

/// Formats a last seen timestamp into a human-readable string.
fn format_last_seen(timestamp: i64) -> String {
    use std::time::{SystemTime, UNIX_EPOCH};

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    let diff = now - timestamp;

    if diff < 60 {
        "last seen just now".to_string()
    } else if diff < 3600 {
        format!("last seen {} min ago", diff / 60)
    } else if diff < 86400 {
        format!("last seen {} hours ago", diff / 3600)
    } else if diff < 604800 {
        format!("last seen {} days ago", diff / 86400)
    } else {
        // Format as date
        use chrono::{Local, TimeZone};
        if let Some(dt) = Local.timestamp_opt(timestamp, 0).single() {
            return format!("last seen {}", dt.format("%b %d"));
        }
        "last seen long ago".to_string()
    }
}

/// Chat action types (typing, recording, etc.).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatAction {
    Typing,
    RecordingVoice,
    RecordingVideo,
    UploadingPhoto,
    UploadingVideo,
    UploadingDocument,
    ChoosingSticker,
}

impl ChatAction {
    /// Returns the action text (e.g., "typing", "recording voice").
    pub fn action_text(&self) -> &'static str {
        match self {
            ChatAction::Typing => "typing",
            ChatAction::RecordingVoice => "recording voice",
            ChatAction::RecordingVideo => "recording video",
            ChatAction::UploadingPhoto => "sending photo",
            ChatAction::UploadingVideo => "sending video",
            ChatAction::UploadingDocument => "sending file",
            ChatAction::ChoosingSticker => "choosing sticker",
        }
    }
}

/// A Telegram user.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: i64,
    pub first_name: String,
    pub last_name: String,
    pub username: Option<String>,
    pub phone_number: Option<String>,
    pub is_contact: bool,
    pub is_mutual_contact: bool,
    #[serde(default)]
    pub status: UserStatus,
}

impl User {
    pub fn display_name(&self) -> String {
        if self.last_name.is_empty() {
            self.first_name.clone()
        } else {
            format!("{} {}", self.first_name, self.last_name)
        }
    }
}

/// Chat type enumeration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ChatKind {
    Private { user_id: i64 },
    Group { member_count: i32 },
    Supergroup { member_count: i32, is_channel: bool },
    Secret { user_id: i64 },
}

/// A Telegram chat (conversation).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chat {
    pub id: i64,
    pub title: String,
    pub kind: ChatKind,
    pub last_message: Option<Message>,
    pub unread_count: i32,
    pub is_muted: bool,
    pub is_pinned: bool,
    pub is_saved_messages: bool,
    pub can_send_messages: bool,
    pub avatar: Option<MediaFile>,
    /// Last outbox message ID that was read by recipient.
    pub last_read_outbox_message_id: i64,
    /// Whether this chat is in the main chat list (not a comment thread etc.)
    pub is_in_chat_list: bool,
}

/// File information for media content.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MediaFile {
    pub id: i32,
    pub size: i64,
    pub local_path: Option<String>,
    pub is_downloaded: bool,
}

/// Brief info about a sticker set (for listing installed sets).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StickerSetInfo {
    pub id: i64,
    pub title: String,
    pub name: String,
    pub thumbnail: Option<MediaFile>,
    pub size: i32,  // Number of stickers in the set
    pub is_animated: bool,
    pub is_video: bool,
}

/// An individual sticker.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sticker {
    pub id: i32,  // file_id for sending
    pub set_id: i64,
    pub emoji: String,
    pub thumbnail: Option<MediaFile>,
    pub sticker_file: Option<MediaFile>,
    pub width: i32,
    pub height: i32,
    pub is_animated: bool,
    pub is_video: bool,
}

/// A full sticker set with all stickers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StickerSet {
    pub id: i64,
    pub title: String,
    pub name: String,
    pub thumbnail: Option<MediaFile>,
    pub stickers: Vec<Sticker>,
    pub is_animated: bool,
    pub is_video: bool,
}

/// Information about a forwarded message's origin.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForwardInfo {
    pub origin_sender_name: String,
    pub origin_date: i64,
}

/// Web page preview embedded in a text message.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebPagePreview {
    pub url: String,
    pub display_url: String,
    pub site_name: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub photo: Option<MediaFile>,
    pub photo_width: i32,
    pub photo_height: i32,
}

/// Information about a message being replied to.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplyInfo {
    pub message_id: i64,
    pub sender_name: String,
    pub content_preview: String,
}

/// Text entity types for rich text formatting.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TextEntityType {
    Bold,
    Italic,
    Underline,
    Strikethrough,
    Spoiler,
    Code,
    Pre { language: Option<String> },
    TextUrl { url: String },
    Url,
    EmailAddress,
    PhoneNumber,
    Mention,
    Hashtag,
    BotCommand,
    CustomEmoji { custom_emoji_id: String },
}

/// A text entity (formatting range).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextEntity {
    pub offset: i32,
    pub length: i32,
    pub entity_type: TextEntityType,
}

/// Formatted text with entities.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FormattedText {
    pub text: String,
    pub entities: Vec<TextEntity>,
}

impl FormattedText {
    pub fn plain(text: String) -> Self {
        Self { text, entities: Vec::new() }
    }

    /// Converts to Pango markup for rendering.
    pub fn to_markup(&self) -> String {
        if self.entities.is_empty() {
            return glib::markup_escape_text(&self.text).to_string();
        }

        let text_chars: Vec<char> = self.text.chars().collect();
        let mut result = String::new();
        let mut pos = 0;

        // Sort entities by offset
        let mut sorted_entities = self.entities.clone();
        sorted_entities.sort_by_key(|e| e.offset);

        // Track open tags for proper nesting
        let mut open_tags: Vec<(i32, &str)> = Vec::new(); // (end_pos, close_tag)

        for entity in &sorted_entities {
            let start = entity.offset as usize;
            let end = (entity.offset + entity.length) as usize;

            // Add text before this entity
            if start > pos {
                let plain: String = text_chars[pos..start.min(text_chars.len())].iter().collect();
                result.push_str(&glib::markup_escape_text(&plain));
            }

            // Close any tags that end before this entity starts
            while let Some(&(end_pos, close_tag)) = open_tags.last() {
                if (end_pos as usize) <= start {
                    result.push_str(close_tag);
                    open_tags.pop();
                } else {
                    break;
                }
            }

            let (open_tag, close_tag) = match &entity.entity_type {
                TextEntityType::Bold => ("<b>", "</b>"),
                TextEntityType::Italic => ("<i>", "</i>"),
                TextEntityType::Underline => ("<u>", "</u>"),
                TextEntityType::Strikethrough => ("<s>", "</s>"),
                TextEntityType::Code => ("<tt>", "</tt>"),
                TextEntityType::Pre { .. } => ("<tt>", "</tt>"),
                TextEntityType::Spoiler => ("<span background=\"@view_fg_color\" foreground=\"@view_fg_color\">", "</span>"),
                TextEntityType::TextUrl { url } => {
                    let escaped_url = glib::markup_escape_text(url);
                    let tag = format!("<a href=\"{}\">", escaped_url);
                    result.push_str(&tag);
                    let entity_text: String = text_chars[start..end.min(text_chars.len())].iter().collect();
                    result.push_str(&glib::markup_escape_text(&entity_text));
                    result.push_str("</a>");
                    pos = end;
                    continue;
                }
                TextEntityType::Url | TextEntityType::EmailAddress => {
                    let entity_text: String = text_chars[start..end.min(text_chars.len())].iter().collect();
                    let escaped_url = glib::markup_escape_text(&entity_text);
                    result.push_str(&format!("<a href=\"{}\">{}</a>", escaped_url, escaped_url));
                    pos = end;
                    continue;
                }
                _ => ("", ""),
            };

            if !open_tag.is_empty() {
                result.push_str(open_tag);
                let entity_text: String = text_chars[start..end.min(text_chars.len())].iter().collect();
                result.push_str(&glib::markup_escape_text(&entity_text));
                result.push_str(close_tag);
                pos = end;
            } else {
                pos = start;
            }
        }

        // Add remaining text
        if pos < text_chars.len() {
            let plain: String = text_chars[pos..].iter().collect();
            result.push_str(&glib::markup_escape_text(&plain));
        }

        result
    }
}

/// Message content types.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MessageContent {
    Text { text: FormattedText },
    Photo {
        caption: String,
        thumbnail: Option<MediaFile>,
        photo: Option<MediaFile>,
        width: i32,
        height: i32,
    },
    Video {
        caption: String,
        thumbnail: Option<MediaFile>,
        video: Option<MediaFile>,
        width: i32,
        height: i32,
        duration: i32,
    },
    Audio { caption: String },
    Document {
        caption: String,
        file_name: String,
        thumbnail: Option<MediaFile>,
        file: Option<MediaFile>,
    },
    Sticker {
        emoji: String,
        thumbnail: Option<MediaFile>,
        sticker: Option<MediaFile>,
        width: i32,
        height: i32,
    },
    Animation {
        caption: String,
        thumbnail: Option<MediaFile>,
        animation: Option<MediaFile>,
        width: i32,
        height: i32,
    },
    Voice { caption: String, duration: i32 },
    VideoNote { duration: i32 },
    Location { latitude: f64, longitude: f64 },
    Contact { first_name: String, last_name: String, phone: String },
    Poll { question: String },
    Unsupported { type_name: String },
}

impl MessageContent {
    /// Returns a short preview text for the message.
    pub fn preview(&self) -> String {
        match self {
            Self::Text { text } => text.text.chars().take(100).collect(),
            Self::Photo { caption, .. } => {
                if caption.is_empty() { "Photo".to_string() } else { format!("Photo: {}", caption) }
            }
            Self::Video { caption, .. } => {
                if caption.is_empty() { "Video".to_string() } else { format!("Video: {}", caption) }
            }
            Self::Audio { caption } => {
                if caption.is_empty() { "Audio".to_string() } else { format!("Audio: {}", caption) }
            }
            Self::Document { file_name, .. } => format!("Document: {}", file_name),
            Self::Sticker { emoji, .. } => format!("{} Sticker", emoji),
            Self::Animation { .. } => "GIF".to_string(),
            Self::Voice { duration, .. } => format!("Voice message ({}s)", duration),
            Self::VideoNote { duration } => format!("Video message ({}s)", duration),
            Self::Location { .. } => "Location".to_string(),
            Self::Contact { first_name, .. } => format!("Contact: {}", first_name),
            Self::Poll { question } => format!("Poll: {}", question),
            Self::Unsupported { type_name } => format!("[{}]", type_name),
        }
    }
}

/// Message delivery status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MessageStatus {
    Sending,
    Sent,
    Delivered,
    Read,
    Failed,
}

/// A Telegram message.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub id: i64,
    pub chat_id: i64,
    pub sender_id: i64,
    pub sender_name: String,
    pub content: MessageContent,
    pub date: i64,  // Unix timestamp
    pub is_outgoing: bool,
    pub status: MessageStatus,
    pub reply_to_message_id: Option<i64>,
    pub is_edited: bool,
    /// When set, this message replaces a temp message (for send succeeded)
    pub replaces_message_id: Option<i64>,
    /// Album ID for grouped media (photos/videos sent together)
    pub media_album_id: Option<i64>,
    /// Forward information if this message was forwarded
    pub forward_info: Option<ForwardInfo>,
    /// Web page preview for text messages with links
    pub web_page: Option<WebPagePreview>,
    /// Reply preview information
    pub reply_info: Option<ReplyInfo>,
    /// View count for channel posts
    pub view_count: Option<i32>,
}

impl Message {
    /// Formats the message time for display.
    pub fn formatted_time(&self) -> String {
        use std::time::{SystemTime, UNIX_EPOCH};

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);

        let diff = now - self.date;

        if diff < 60 {
            "now".to_string()
        } else if diff < 3600 {
            format!("{}m", diff / 60)
        } else if diff < 86400 {
            format!("{}h", diff / 3600)
        } else if diff < 604800 {
            format!("{}d", diff / 86400)
        } else {
            // Format as date
            let secs = self.date as u64;
            let days = secs / 86400;
            let years = 1970 + days / 365;
            let month = (days % 365) / 30 + 1;
            let day = (days % 365) % 30 + 1;
            format!("{:02}/{:02}/{}", day, month, years % 100)
        }
    }
}

/// Authorization state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthState {
    WaitTdlibParameters,
    WaitPhoneNumber,
    WaitCode { code_info: String },
    WaitPassword { hint: String },
    WaitRegistration,
    Ready,
    Closing,
    Closed,
}

/// Connection state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionState {
    WaitingForNetwork,
    ConnectingToProxy,
    Connecting,
    Updating,
    Ready,
}

/// Represents a media item for viewing in MediaViewer.
/// Used for unified navigation through all photos and videos in a chat.
#[derive(Debug, Clone)]
pub enum MediaItem {
    Photo {
        message_id: i64,
        thumbnail: Option<MediaFile>,
        photo: Option<MediaFile>,
        width: i32,
        height: i32,
        caption: String,
    },
    Video {
        message_id: i64,
        thumbnail: Option<MediaFile>,
        video: Option<MediaFile>,
        width: i32,
        height: i32,
        duration: i32,
        caption: String,
    },
}

impl MediaItem {
    /// Returns the message ID this media belongs to.
    pub fn message_id(&self) -> i64 {
        match self {
            MediaItem::Photo { message_id, .. } => *message_id,
            MediaItem::Video { message_id, .. } => *message_id,
        }
    }

    /// Returns the thumbnail file if available.
    pub fn thumbnail(&self) -> Option<&MediaFile> {
        match self {
            MediaItem::Photo { thumbnail, .. } => thumbnail.as_ref(),
            MediaItem::Video { thumbnail, .. } => thumbnail.as_ref(),
        }
    }

    /// Returns the full-quality file (photo or video).
    pub fn full_file(&self) -> Option<&MediaFile> {
        match self {
            MediaItem::Photo { photo, .. } => photo.as_ref(),
            MediaItem::Video { video, .. } => video.as_ref(),
        }
    }

    /// Returns true if this is a video.
    pub fn is_video(&self) -> bool {
        matches!(self, MediaItem::Video { .. })
    }

    /// Returns the local path of the best available file (full or thumbnail).
    pub fn best_path(&self) -> Option<&String> {
        self.full_file()
            .and_then(|f| f.local_path.as_ref())
            .or_else(|| self.thumbnail().and_then(|t| t.local_path.as_ref()))
    }

    /// Returns the caption text.
    pub fn caption(&self) -> &str {
        match self {
            MediaItem::Photo { caption, .. } => caption,
            MediaItem::Video { caption, .. } => caption,
        }
    }

    /// Returns video duration in seconds, or None for photos.
    pub fn duration(&self) -> Option<i32> {
        match self {
            MediaItem::Photo { .. } => None,
            MediaItem::Video { duration, .. } => Some(*duration),
        }
    }
}
