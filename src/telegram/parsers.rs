//! Parsing helpers for TDLib JSON responses.

use serde_json::Value;

use crate::tdlib::get_type;
use super::types::*;
use super::TelegramService;

impl TelegramService {
    /// Parses a TDLib user status object.
    pub(super) fn parse_user_status(status: &Value) -> UserStatus {
        match get_type(status) {
            Some("userStatusOnline") => UserStatus::Online,
            Some("userStatusOffline") => UserStatus::Offline {
                last_seen: status.get("was_online").and_then(|v| v.as_i64()).unwrap_or(0)
            },
            Some("userStatusRecently") => UserStatus::Recently,
            Some("userStatusLastWeek") => UserStatus::LastWeek,
            Some("userStatusLastMonth") => UserStatus::LastMonth,
            _ => UserStatus::Unknown,
        }
    }

    /// Parses a TDLib chat action object.
    pub(super) fn parse_chat_action(action: &Value) -> Option<ChatAction> {
        match get_type(action) {
            Some("chatActionTyping") => Some(ChatAction::Typing),
            Some("chatActionRecordingVoiceNote") => Some(ChatAction::RecordingVoice),
            Some("chatActionRecordingVideoNote") => Some(ChatAction::RecordingVideo),
            Some("chatActionUploadingPhoto") => Some(ChatAction::UploadingPhoto),
            Some("chatActionUploadingVideo") => Some(ChatAction::UploadingVideo),
            Some("chatActionUploadingDocument") => Some(ChatAction::UploadingDocument),
            Some("chatActionChoosingSticker") => Some(ChatAction::ChoosingSticker),
            Some("chatActionCancel") => None,
            _ => None,
        }
    }

    /// Parses a TDLib user object.
    pub(super) fn parse_user(user: &Value) -> Option<User> {
        let status = user.get("status")
            .map(Self::parse_user_status)
            .unwrap_or_default();

        Some(User {
            id: user.get("id")?.as_i64()?,
            first_name: user.get("first_name")?.as_str()?.to_string(),
            last_name: user.get("last_name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            username: user.get("usernames")
                .and_then(|u| u.get("editable_username"))
                .and_then(|u| u.as_str())
                .map(|s| s.to_string()),
            phone_number: user.get("phone_number").and_then(|v| v.as_str()).map(|s| s.to_string()),
            is_contact: user.get("is_contact").and_then(|v| v.as_bool()).unwrap_or(false),
            is_mutual_contact: user.get("is_mutual_contact").and_then(|v| v.as_bool()).unwrap_or(false),
            status,
        })
    }

    /// Parses a TDLib chat object.
    pub(super) fn parse_chat(&self, chat: &Value) -> Option<Chat> {
        let chat_type = chat.get("type")?;
        let type_name = get_type(chat_type)?;

        let kind = match type_name {
            "chatTypePrivate" => ChatKind::Private {
                user_id: chat_type.get("user_id")?.as_i64()?,
            },
            "chatTypeBasicGroup" => ChatKind::Group {
                member_count: 0,
            },
            "chatTypeSupergroup" => ChatKind::Supergroup {
                member_count: 0,
                is_channel: chat_type.get("is_channel").and_then(|v| v.as_bool()).unwrap_or(false),
            },
            "chatTypeSecret" => ChatKind::Secret {
                user_id: chat_type.get("user_id")?.as_i64()?,
            },
            _ => return None,
        };

        let last_message = chat.get("last_message").and_then(|m| self.parse_message(m));

        let avatar = chat.get("photo")
            .and_then(|photo| photo.get("small"))
            .and_then(Self::parse_file);

        let is_saved_messages = if let ChatKind::Private { user_id } = kind {
            self.current_user_id.borrow().map(|my_id| user_id == my_id).unwrap_or(false)
        } else {
            false
        };

        // Check if user can send messages (from permissions)
        let can_send_messages = chat.get("permissions")
            .and_then(|p| p.get("can_send_basic_messages"))
            .and_then(|v| v.as_bool())
            .unwrap_or(true);  // Default to true for private chats etc.

        // Check if chat is muted (mute_for > 0 means muted)
        let is_muted = chat.get("notification_settings")
            .and_then(|ns| ns.get("mute_for"))
            .and_then(|v| v.as_i64())
            .map(|mute_for| mute_for > 0)
            .unwrap_or(false);

        // Check if chat is in main chat list (has a position in chatListMain)
        let positions = chat.get("positions").and_then(|p| p.as_array());
        let is_in_chat_list = positions
            .map(|arr| arr.iter().any(|pos| {
                pos.get("list")
                    .and_then(|l| l.get("@type"))
                    .and_then(|t| t.as_str())
                    .map(|t| t == "chatListMain")
                    .unwrap_or(false)
            }))
            .unwrap_or(false);

        let is_pinned = positions
            .map(|arr| arr.iter().any(|pos| {
                let is_main = pos.get("list")
                    .and_then(|l| l.get("@type"))
                    .and_then(|t| t.as_str())
                    .map(|t| t == "chatListMain")
                    .unwrap_or(false);
                is_main && pos.get("is_pinned").and_then(|v| v.as_bool()).unwrap_or(false)
            }))
            .unwrap_or(false);

        Some(Chat {
            id: chat.get("id")?.as_i64()?,
            title: chat.get("title")?.as_str()?.to_string(),
            kind,
            last_message,
            unread_count: chat.get("unread_count").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
            is_muted,
            is_pinned,
            is_saved_messages,
            can_send_messages,
            avatar,
            last_read_outbox_message_id: chat.get("last_read_outbox_message_id")
                .and_then(|v| v.as_i64())
                .unwrap_or(0),
            is_in_chat_list,
        })
    }

    /// Parses a TDLib formattedText object.
    pub(super) fn parse_formatted_text(ft: &Value) -> FormattedText {
        let text = ft.get("text").and_then(|t| t.as_str()).unwrap_or("").to_string();
        let entities = ft.get("entities")
            .and_then(|e| e.as_array())
            .map(|arr| arr.iter().filter_map(Self::parse_text_entity).collect())
            .unwrap_or_default();
        FormattedText { text, entities }
    }

    fn parse_text_entity(entity: &Value) -> Option<TextEntity> {
        let offset = entity.get("offset")?.as_i64()? as i32;
        let length = entity.get("length")?.as_i64()? as i32;
        let entity_type_obj = entity.get("type")?;
        let type_name = get_type(entity_type_obj)?;

        let entity_type = match type_name {
            "textEntityTypeBold" => TextEntityType::Bold,
            "textEntityTypeItalic" => TextEntityType::Italic,
            "textEntityTypeUnderline" => TextEntityType::Underline,
            "textEntityTypeStrikethrough" => TextEntityType::Strikethrough,
            "textEntityTypeSpoiler" => TextEntityType::Spoiler,
            "textEntityTypeCode" => TextEntityType::Code,
            "textEntityTypePre" => TextEntityType::Pre {
                language: entity_type_obj.get("language").and_then(|l| l.as_str()).map(|s| s.to_string())
            },
            "textEntityTypeTextUrl" => TextEntityType::TextUrl {
                url: entity_type_obj.get("url")?.as_str()?.to_string()
            },
            "textEntityTypeUrl" => TextEntityType::Url,
            "textEntityTypeEmailAddress" => TextEntityType::EmailAddress,
            "textEntityTypePhoneNumber" => TextEntityType::PhoneNumber,
            "textEntityTypeMention" => TextEntityType::Mention,
            "textEntityTypeHashtag" => TextEntityType::Hashtag,
            "textEntityTypeBotCommand" => TextEntityType::BotCommand,
            "textEntityTypeCustomEmoji" => TextEntityType::CustomEmoji {
                custom_emoji_id: entity_type_obj.get("custom_emoji_id")?.as_str()?.to_string()
            },
            _ => return None,
        };
        Some(TextEntity { offset, length, entity_type })
    }

    /// Parses a TDLib file object into MediaFile.
    pub(super) fn parse_file(file: &Value) -> Option<MediaFile> {
        let id = file.get("id")?.as_i64()? as i32;
        let size = file.get("size").and_then(|v| v.as_i64()).unwrap_or(0);
        let local = file.get("local")?;
        let is_downloaded = local.get("is_downloading_completed")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let local_path = if is_downloaded {
            local.get("path").and_then(|p| p.as_str()).map(|s| s.to_string())
        } else {
            None
        };

        Some(MediaFile {
            id,
            size,
            local_path,
            is_downloaded,
        })
    }

    /// Parses a sticker set info (brief, for listing).
    pub(super) fn parse_sticker_set_info(set: &Value) -> Option<StickerSetInfo> {
        let sticker_type = set.get("sticker_type");
        let is_animated = sticker_type
            .and_then(|t| get_type(t))
            .map(|t| t == "stickerTypeAnimated")
            .unwrap_or(false);
        let is_video = sticker_type
            .and_then(|t| get_type(t))
            .map(|t| t == "stickerTypeVideo")
            .unwrap_or(false);

        let thumbnail = set.get("thumbnail")
            .and_then(|t| t.get("file"))
            .and_then(Self::parse_file);

        let id = set.get("id").and_then(|v| {
            v.as_i64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        });
        let title = set.get("title").and_then(|v| v.as_str());
        let name = set.get("name").and_then(|v| v.as_str());

        if id.is_none() || title.is_none() || name.is_none() {
            return None;
        }

        Some(StickerSetInfo {
            id: id?,
            title: title?.to_string(),
            name: name?.to_string(),
            thumbnail,
            size: set.get("size").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
            is_animated,
            is_video,
        })
    }

    /// Parses a full sticker set with all stickers.
    pub(super) fn parse_sticker_set(set: &Value) -> Option<StickerSet> {
        let sticker_type = set.get("sticker_type");
        let is_animated = sticker_type
            .and_then(|t| get_type(t))
            .map(|t| t == "stickerTypeAnimated")
            .unwrap_or(false);
        let is_video = sticker_type
            .and_then(|t| get_type(t))
            .map(|t| t == "stickerTypeVideo")
            .unwrap_or(false);

        let thumbnail = set.get("thumbnail")
            .and_then(|t| t.get("file"))
            .and_then(Self::parse_file);

        let stickers = set.get("stickers")
            .and_then(|s| s.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|sticker| Self::parse_sticker(sticker))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        let id = set.get("id").and_then(|v| {
            v.as_i64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        })?;

        Some(StickerSet {
            id,
            title: set.get("title")?.as_str()?.to_string(),
            name: set.get("name")?.as_str()?.to_string(),
            thumbnail,
            stickers,
            is_animated,
            is_video,
        })
    }

    /// Parses a single sticker.
    pub(super) fn parse_sticker(sticker: &Value) -> Option<Sticker> {
        let sticker_type = sticker.get("type");
        let is_animated = sticker_type
            .and_then(|t| get_type(t))
            .map(|t| t == "stickerTypeAnimated")
            .unwrap_or(false);
        let is_video = sticker_type
            .and_then(|t| get_type(t))
            .map(|t| t == "stickerTypeVideo")
            .unwrap_or(false);

        let thumbnail = sticker.get("thumbnail")
            .and_then(|t| t.get("file"))
            .and_then(Self::parse_file);

        let sticker_file = sticker.get("sticker").and_then(Self::parse_file);

        let id = sticker_file.as_ref().map(|f| f.id).unwrap_or(0);

        let set_id = sticker.get("set_id").and_then(|v| {
            v.as_i64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        }).unwrap_or(0);

        Some(Sticker {
            id,
            set_id,
            emoji: sticker.get("emoji").and_then(|e| e.as_str()).unwrap_or("").to_string(),
            thumbnail,
            sticker_file,
            width: sticker.get("width").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
            height: sticker.get("height").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
            is_animated,
            is_video,
        })
    }

    /// Parses a TDLib message object.
    pub(super) fn parse_message(&self, msg: &Value) -> Option<Message> {
        let content = msg.get("content")?;
        let content_type = get_type(content)?;

        let web_page = if content_type == "messageText" {
            content.get("web_page").and_then(|wp| {
                Some(WebPagePreview {
                    url: wp.get("url")?.as_str()?.to_string(),
                    display_url: wp.get("display_url").and_then(|u| u.as_str()).unwrap_or("").to_string(),
                    site_name: wp.get("site_name").and_then(|s| s.as_str()).map(|s| s.to_string()),
                    title: wp.get("title").and_then(|t| t.as_str()).map(|s| s.to_string()),
                    description: wp.get("description").and_then(|d| d.get("text")).and_then(|t| t.as_str()).map(|s| s.to_string()),
                    photo: wp.get("photo").and_then(|p| {
                        let sizes = p.get("sizes")?.as_array()?;
                        let size = if sizes.len() > 1 { sizes.get(1) } else { sizes.first() };
                        size.and_then(|s| s.get("photo")).and_then(Self::parse_file)
                    }),
                    photo_width: wp.get("photo").and_then(|p| p.get("sizes")).and_then(|s| s.as_array())
                        .and_then(|sizes| if sizes.len() > 1 { sizes.get(1) } else { sizes.first() })
                        .and_then(|s| s.get("width")).and_then(|w| w.as_i64()).unwrap_or(0) as i32,
                    photo_height: wp.get("photo").and_then(|p| p.get("sizes")).and_then(|s| s.as_array())
                        .and_then(|sizes| if sizes.len() > 1 { sizes.get(1) } else { sizes.first() })
                        .and_then(|s| s.get("height")).and_then(|h| h.as_i64()).unwrap_or(0) as i32,
                })
            })
        } else {
            None
        };

        let parsed_content = self.parse_message_content(content, content_type)?;

        let sender_id = msg.get("sender_id")?;
        let (sender_user_id, sender_name) = match get_type(sender_id)? {
            "messageSenderUser" => {
                let uid = sender_id.get("user_id")?.as_i64()?;
                let name = self.users.borrow()
                    .get(&uid)
                    .map(|u| u.display_name())
                    .unwrap_or_else(|| format!("User {}", uid));
                (uid, name)
            }
            "messageSenderChat" => {
                let cid = sender_id.get("chat_id")?.as_i64()?;
                let name = self.chats.borrow()
                    .get(&cid)
                    .map(|c| c.title.clone())
                    .unwrap_or_else(|| format!("Chat {}", cid));
                (cid, name)
            }
            _ => return None,
        };

        let status = if let Some(sending_state) = msg.get("sending_state") {
            match get_type(sending_state) {
                Some("messageSendingStatePending") => MessageStatus::Sending,
                Some("messageSendingStateFailed") => MessageStatus::Failed,
                _ => MessageStatus::Sent,
            }
        } else {
            MessageStatus::Sent
        };

        let media_album_id = msg.get("media_album_id")
            .and_then(|v| v.as_i64())
            .filter(|&id| id != 0);

        let forward_info = self.parse_forward_info(msg.get("forward_info"));

        let reply_to_message_id = msg.get("reply_to")
            .and_then(|r| r.get("message_id"))
            .and_then(|m| m.as_i64());

        let reply_info = reply_to_message_id.map(|mid| ReplyInfo {
            message_id: mid,
            sender_name: String::new(),
            content_preview: String::new(),
        });

        // Parse view count from interaction_info (for channel posts)
        let view_count = msg.get("interaction_info")
            .and_then(|info| info.get("view_count"))
            .and_then(|v| v.as_i64())
            .map(|v| v as i32)
            .filter(|&v| v > 0);

        Some(Message {
            id: msg.get("id")?.as_i64()?,
            chat_id: msg.get("chat_id")?.as_i64()?,
            sender_id: sender_user_id,
            sender_name,
            content: parsed_content,
            date: msg.get("date")?.as_i64()?,
            is_outgoing: msg.get("is_outgoing").and_then(|v| v.as_bool()).unwrap_or(false),
            status,
            reply_to_message_id,
            is_edited: msg.get("edit_date").and_then(|v| v.as_i64()).unwrap_or(0) > 0,
            replaces_message_id: None,
            media_album_id,
            forward_info,
            web_page,
            reply_info,
            view_count,
        })
    }

    pub(super) fn parse_message_content(&self, content: &Value, content_type: &str) -> Option<MessageContent> {
        Some(match content_type {
            "messageText" => {
                let text = content.get("text")
                    .map(Self::parse_formatted_text)
                    .unwrap_or_default();
                MessageContent::Text { text }
            }
            "messagePhoto" => {
                let caption = content.get("caption")
                    .and_then(|c| c.get("text"))
                    .and_then(|t| t.as_str())
                    .unwrap_or("")
                    .to_string();

                let photo = content.get("photo");
                let sizes = photo.and_then(|p| p.get("sizes")).and_then(|s| s.as_array());

                let (thumbnail, photo_file, width, height) = if let Some(sizes) = sizes {
                    let smallest = sizes.first();
                    let largest = sizes.last();
                    let thumb = smallest.and_then(|s| s.get("photo")).and_then(Self::parse_file);
                    let full = largest.and_then(|s| s.get("photo")).and_then(Self::parse_file);
                    let w = largest.and_then(|s| s.get("width")).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                    let h = largest.and_then(|s| s.get("height")).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                    (thumb, full, w, h)
                } else {
                    (None, None, 0, 0)
                };

                MessageContent::Photo { caption, thumbnail, photo: photo_file, width, height }
            }
            "messageVideo" => {
                let caption = content.get("caption")
                    .and_then(|c| c.get("text"))
                    .and_then(|t| t.as_str())
                    .unwrap_or("")
                    .to_string();

                let video_obj = content.get("video");
                let thumbnail = video_obj
                    .and_then(|v| v.get("thumbnail"))
                    .and_then(|t| t.get("file"))
                    .and_then(Self::parse_file);
                let video = video_obj.and_then(|v| v.get("video")).and_then(Self::parse_file);
                let width = video_obj.and_then(|v| v.get("width")).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                let height = video_obj.and_then(|v| v.get("height")).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                let duration = video_obj.and_then(|v| v.get("duration")).and_then(|v| v.as_i64()).unwrap_or(0) as i32;

                MessageContent::Video { caption, thumbnail, video, width, height, duration }
            }
            "messageAudio" => {
                let caption = content.get("caption")
                    .and_then(|c| c.get("text"))
                    .and_then(|t| t.as_str())
                    .unwrap_or("")
                    .to_string();
                MessageContent::Audio { caption }
            }
            "messageDocument" => {
                let caption = content.get("caption")
                    .and_then(|c| c.get("text"))
                    .and_then(|t| t.as_str())
                    .unwrap_or("")
                    .to_string();
                let doc = content.get("document");
                let file_name = doc
                    .and_then(|d| d.get("file_name"))
                    .and_then(|f| f.as_str())
                    .unwrap_or("document")
                    .to_string();
                let thumbnail = doc
                    .and_then(|d| d.get("thumbnail"))
                    .and_then(|t| t.get("file"))
                    .and_then(Self::parse_file);
                let file = doc.and_then(|d| d.get("document")).and_then(Self::parse_file);

                MessageContent::Document { caption, file_name, thumbnail, file }
            }
            "messageSticker" => {
                let sticker_obj = content.get("sticker");
                let emoji = sticker_obj
                    .and_then(|s| s.get("emoji"))
                    .and_then(|e| e.as_str())
                    .unwrap_or("📎")
                    .to_string();
                let thumbnail = sticker_obj
                    .and_then(|s| s.get("thumbnail"))
                    .and_then(|t| t.get("file"))
                    .and_then(Self::parse_file);
                let sticker = sticker_obj.and_then(|s| s.get("sticker")).and_then(Self::parse_file);
                let width = sticker_obj.and_then(|s| s.get("width")).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                let height = sticker_obj.and_then(|s| s.get("height")).and_then(|v| v.as_i64()).unwrap_or(0) as i32;

                MessageContent::Sticker { emoji, thumbnail, sticker, width, height }
            }
            "messageAnimatedEmoji" => {
                let emoji = content.get("emoji")
                    .and_then(|e| e.as_str())
                    .unwrap_or("😀")
                    .to_string();
                MessageContent::Text { text: FormattedText::plain(emoji) }
            }
            "messageAnimation" => {
                let caption = content.get("caption")
                    .and_then(|c| c.get("text"))
                    .and_then(|t| t.as_str())
                    .unwrap_or("")
                    .to_string();
                let anim_obj = content.get("animation");
                let thumbnail = anim_obj
                    .and_then(|a| a.get("thumbnail"))
                    .and_then(|t| t.get("file"))
                    .and_then(Self::parse_file);
                let animation = anim_obj.and_then(|a| a.get("animation")).and_then(Self::parse_file);
                let width = anim_obj.and_then(|a| a.get("width")).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                let height = anim_obj.and_then(|a| a.get("height")).and_then(|v| v.as_i64()).unwrap_or(0) as i32;

                MessageContent::Animation { caption, thumbnail, animation, width, height }
            }
            "messageVoiceNote" => {
                let caption = content.get("caption")
                    .and_then(|c| c.get("text"))
                    .and_then(|t| t.as_str())
                    .unwrap_or("")
                    .to_string();
                let duration = content.get("voice_note")
                    .and_then(|v| v.get("duration"))
                    .and_then(|d| d.as_i64())
                    .unwrap_or(0) as i32;
                MessageContent::Voice { caption, duration }
            }
            "messageVideoNote" => {
                let duration = content.get("video_note")
                    .and_then(|v| v.get("duration"))
                    .and_then(|d| d.as_i64())
                    .unwrap_or(0) as i32;
                MessageContent::VideoNote { duration }
            }
            "messageLocation" => {
                let location = content.get("location")?;
                MessageContent::Location {
                    latitude: location.get("latitude")?.as_f64()?,
                    longitude: location.get("longitude")?.as_f64()?,
                }
            }
            "messageContact" => {
                let contact = content.get("contact")?;
                MessageContent::Contact {
                    first_name: contact.get("first_name").and_then(|f| f.as_str()).unwrap_or("").to_string(),
                    last_name: contact.get("last_name").and_then(|l| l.as_str()).unwrap_or("").to_string(),
                    phone: contact.get("phone_number").and_then(|p| p.as_str()).unwrap_or("").to_string(),
                }
            }
            "messagePoll" => {
                let question = content.get("poll")
                    .and_then(|p| p.get("question"))
                    .and_then(|q| q.get("text"))
                    .and_then(|t| t.as_str())
                    .unwrap_or("Poll")
                    .to_string();
                MessageContent::Poll { question }
            }
            _ => MessageContent::Unsupported {
                type_name: content_type.to_string(),
            },
        })
    }

    fn parse_forward_info(&self, forward_info: Option<&Value>) -> Option<ForwardInfo> {
        let fi = forward_info?;
        let origin = fi.get("origin")?;
        let origin_type = get_type(origin)?;
        let origin_sender_name = match origin_type {
            "messageOriginUser" => {
                let user_id = origin.get("sender_user_id")?.as_i64()?;
                self.users.borrow()
                    .get(&user_id)
                    .map(|u| u.display_name())
                    .unwrap_or_else(|| format!("User {}", user_id))
            }
            "messageOriginChat" => {
                let chat_id = origin.get("sender_chat_id")?.as_i64()?;
                self.chats.borrow()
                    .get(&chat_id)
                    .map(|c| c.title.clone())
                    .unwrap_or_else(|| "Unknown Chat".to_string())
            }
            "messageOriginChannel" => {
                let chat_id = origin.get("chat_id")?.as_i64()?;
                self.chats.borrow()
                    .get(&chat_id)
                    .map(|c| c.title.clone())
                    .unwrap_or_else(|| "Unknown Channel".to_string())
            }
            "messageOriginHiddenUser" => {
                origin.get("sender_name")?.as_str()?.to_string()
            }
            _ => "Unknown".to_string(),
        };
        let origin_date = fi.get("date").and_then(|d| d.as_i64()).unwrap_or(0);
        Some(ForwardInfo { origin_sender_name, origin_date })
    }
}
