use adw::prelude::*;
use adw::subclass::prelude::*;
use gtk::glib;

use crate::telegram::{Chat, ChatKind, MessageContent, UserStatus};

mod imp {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    pub struct ChatRow {
        pub chat_id: RefCell<i64>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ChatRow {
        const NAME: &'static str = "ChatRow";
        type Type = super::ChatRow;
        type ParentType = gtk::ListBoxRow;
    }

    impl ObjectImpl for ChatRow {}
    impl WidgetImpl for ChatRow {}
    impl ListBoxRowImpl for ChatRow {}
}

glib::wrapper! {
    pub struct ChatRow(ObjectSubclass<imp::ChatRow>)
        @extends gtk::ListBoxRow, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Actionable;
}

// Constant row height for consistent UI
const ROW_HEIGHT: i32 = 64;

impl ChatRow {
    pub fn new(chat: &Chat) -> Self {
        Self::new_with_options(chat, false, None)
    }

    pub fn new_with_mode(chat: &Chat, compact: bool) -> Self {
        Self::new_with_options(chat, compact, None)
    }

    pub fn new_with_options(chat: &Chat, compact: bool, user_status: Option<UserStatus>) -> Self {
        let row: Self = glib::Object::new();
        if compact {
            row.setup_compact_ui(chat, user_status);
        } else {
            row.setup_full_ui(chat, user_status);
        }
        row
    }

    pub fn chat_id(&self) -> i64 {
        *self.imp().chat_id.borrow()
    }

    /// Compact mode: avatar only with unread badge
    fn setup_compact_ui(&self, chat: &Chat, user_status: Option<UserStatus>) {
        *self.imp().chat_id.borrow_mut() = chat.id;

        let display_title = if chat.is_saved_messages {
            "Saved Messages".to_string()
        } else {
            chat.title.clone()
        };

        let container = gtk::Box::new(gtk::Orientation::Vertical, 0);
        container.set_halign(gtk::Align::Center);
        container.set_valign(gtk::Align::Center);
        container.set_height_request(ROW_HEIGHT);
        container.set_margin_top(4);
        container.set_margin_bottom(4);

        // Avatar with overlay for unread badge
        let overlay = gtk::Overlay::new();

        // Use bookmark icon for Saved Messages
        let avatar_widget: gtk::Widget = if chat.is_saved_messages {
            let icon = gtk::Image::from_icon_name("user-bookmarks-symbolic");
            icon.set_pixel_size(48);
            icon.add_css_class("saved-messages-icon");
            icon.upcast()
        } else {
            let avatar = adw::Avatar::new(48, Some(&display_title), true);
            // Set custom avatar image if downloaded
            if let Some(ref avatar_file) = chat.avatar {
                if let Some(ref path) = avatar_file.local_path {
                    if let Ok(texture) = gtk::gdk::Texture::from_filename(path) {
                        avatar.set_custom_image(Some(&texture));
                    }
                }
            }
            avatar.upcast()
        };

        overlay.set_child(Some(&avatar_widget));

        // Unread badge in corner
        if chat.unread_count > 0 {
            let badge = gtk::Label::new(Some(&chat.unread_count.to_string()));
            badge.add_css_class("unread-badge");
            badge.set_halign(gtk::Align::End);
            badge.set_valign(gtk::Align::End);
            if chat.is_muted {
                badge.add_css_class("muted");
            }
            overlay.add_overlay(&badge);
        }

        // Online indicator for private chats
        if let Some(status) = user_status {
            if status.is_online() {
                let online_dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
                online_dot.set_halign(gtk::Align::End);
                online_dot.set_valign(gtk::Align::End);
                online_dot.set_margin_end(2);
                online_dot.set_margin_bottom(2);
                online_dot.set_size_request(12, 12);
                online_dot.add_css_class("online-indicator");
                overlay.add_overlay(&online_dot);
            }
        }

        container.append(&overlay);
        self.set_child(Some(&container));
        self.set_tooltip_text(Some(&display_title));
    }

    /// Full mode: avatar + name + preview + time
    fn setup_full_ui(&self, chat: &Chat, user_status: Option<UserStatus>) {
        *self.imp().chat_id.borrow_mut() = chat.id;

        let hbox = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        hbox.set_margin_start(12);
        hbox.set_margin_end(12);
        hbox.set_height_request(ROW_HEIGHT);
        hbox.set_valign(gtk::Align::Center);

        // Display title - use "Saved Messages" for saved messages chat
        let display_title = if chat.is_saved_messages {
            "Saved Messages".to_string()
        } else {
            chat.title.clone()
        };

        // Avatar with overlay for online indicator
        let overlay = gtk::Overlay::new();

        // Avatar (colored circle with initial, or custom image if available)
        // Use bookmark icon for Saved Messages
        let avatar_widget: gtk::Widget = if chat.is_saved_messages {
            let icon = gtk::Image::from_icon_name("user-bookmarks-symbolic");
            icon.set_pixel_size(48);
            icon.add_css_class("saved-messages-icon");
            icon.upcast()
        } else {
            let avatar = adw::Avatar::new(48, Some(&display_title), true);
            // Set custom avatar image if downloaded
            if let Some(ref avatar_file) = chat.avatar {
                if let Some(ref path) = avatar_file.local_path {
                    if let Ok(texture) = gtk::gdk::Texture::from_filename(path) {
                        avatar.set_custom_image(Some(&texture));
                    }
                }
            }
            avatar.upcast()
        };

        overlay.set_child(Some(&avatar_widget));

        // Online indicator for private chats
        if let Some(status) = user_status {
            if status.is_online() {
                let online_dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
                online_dot.set_halign(gtk::Align::End);
                online_dot.set_valign(gtk::Align::End);
                online_dot.set_margin_end(2);
                online_dot.set_margin_bottom(2);
                online_dot.set_size_request(12, 12);
                online_dot.add_css_class("online-indicator");
                overlay.add_overlay(&online_dot);
            }
        }

        // Chat info (name, preview, subtitle)
        let info_box = gtk::Box::new(gtk::Orientation::Vertical, 2);
        info_box.set_hexpand(true);
        info_box.set_valign(gtk::Align::Center);

        // Top row: name and time
        let top_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);

        let name_label = gtk::Label::new(Some(&display_title));
        name_label.set_halign(gtk::Align::Start);
        name_label.set_hexpand(true);
        name_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        name_label.set_lines(1);
        name_label.set_single_line_mode(true);
        name_label.add_css_class("heading");

        let time_label = gtk::Label::new(None);
        time_label.set_halign(gtk::Align::End);
        time_label.add_css_class("dim-label");
        time_label.add_css_class("caption");

        top_row.append(&name_label);

        // Pinned indicator
        if chat.is_pinned {
            let pin_icon = gtk::Image::from_icon_name("view-pin-symbolic");
            pin_icon.add_css_class("dim-label");
            pin_icon.set_pixel_size(14);
            top_row.append(&pin_icon);
        }

        top_row.append(&time_label);

        // Bottom row: preview/subtitle
        let bottom_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);

        let preview_label = gtk::Label::new(None);
        preview_label.set_halign(gtk::Align::Start);
        preview_label.set_hexpand(true);
        preview_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        preview_label.set_lines(1);  // Force single line
        preview_label.set_single_line_mode(true);
        preview_label.add_css_class("dim-label");

        // Set preview based on last message
        if let Some(ref last_msg) = chat.last_message {
            // Format time like Telegram: time for today, day for this week, date for older
            let time_str = format_chat_time(last_msg.date);
            time_label.set_label(&time_str);

            let text = match &last_msg.content {
                MessageContent::Text { text } => clean_preview_text(&text.text),
                MessageContent::Photo { caption, .. } => {
                    if caption.is_empty() { "Photo".to_string() } else { format!("Photo: {}", clean_preview_text(caption)) }
                }
                MessageContent::Video { caption, .. } => {
                    if caption.is_empty() { "Video".to_string() } else { format!("Video: {}", clean_preview_text(caption)) }
                }
                MessageContent::Document { file_name, .. } => format!("Document: {}", file_name),
                MessageContent::Sticker { emoji, .. } => format!("{} Sticker", emoji),
                MessageContent::Voice { .. } => "Voice message".to_string(),
                MessageContent::VideoNote { .. } => "Video message".to_string(),
                _ => "Message".to_string(),
            };

            let preview = if last_msg.is_outgoing {
                format!("You: {}", text)
            } else {
                match &chat.kind {
                    ChatKind::Private { .. } | ChatKind::Secret { .. } => text,
                    ChatKind::Group { .. } | ChatKind::Supergroup { .. } => {
                        format!("{}: {}", last_msg.sender_name, text)
                    }
                }
            };
            preview_label.set_label(&preview);
        }

        // Unread badge or muted icon
        if chat.unread_count > 0 {
            let badge = gtk::Label::new(Some(&chat.unread_count.to_string()));
            badge.set_halign(gtk::Align::End);
            badge.set_valign(gtk::Align::Center);
            badge.add_css_class("unread-badge");
            if chat.is_muted {
                badge.add_css_class("muted");
            }
            bottom_row.append(&preview_label);
            bottom_row.append(&badge);
        } else {
            bottom_row.append(&preview_label);
        }

        // Muted icon next to name if muted
        if chat.is_muted {
            let muted_icon = gtk::Image::from_icon_name("audio-volume-muted-symbolic");
            muted_icon.add_css_class("dim-label");
            muted_icon.set_pixel_size(14);
            top_row.append(&muted_icon);
        }

        info_box.append(&top_row);
        info_box.append(&bottom_row);

        hbox.append(&overlay);
        hbox.append(&info_box);

        self.set_child(Some(&hbox));
    }
}

/// Cleans up text for preview by replacing URLs with placeholder.
fn clean_preview_text(text: &str) -> String {
    // Simple URL regex pattern - matches http(s):// URLs
    let mut result = String::new();
    let mut chars = text.chars().peekable();
    let mut in_url = false;
    let mut url_added = false;

    while let Some(c) = chars.next() {
        if !in_url {
            // Check for URL start
            if c == 'h' {
                let rest: String = std::iter::once(c).chain(chars.clone().take(7)).collect();
                if rest.starts_with("https://") || rest.starts_with("http://") {
                    in_url = true;
                    if !url_added {
                        // Don't add placeholder if there's other text, just skip the URL
                    }
                    continue;
                }
            }
            result.push(c);
        } else {
            // In URL - skip until whitespace
            if c.is_whitespace() {
                in_url = false;
                url_added = true;
                result.push(c);
            }
            // Skip URL characters
        }
    }

    // Clean up multiple spaces and trim
    let cleaned: String = result
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    if cleaned.is_empty() && text.contains("http") {
        "Link".to_string()
    } else {
        cleaned
    }
}

/// Formats a timestamp like Telegram:
/// - Time (HH:MM) for today
/// - Day name (Mon, Tue...) for this week
/// - Date (DD.MM.YY) for older
fn format_chat_time(timestamp: i64) -> String {
    use chrono::{Local, TimeZone};

    let now = Local::now();
    let dt = match Local.timestamp_opt(timestamp, 0).single() {
        Some(d) => d,
        None => return String::new(),
    };

    let diff = now.signed_duration_since(dt);

    // Today: show time
    if diff.num_seconds() < 86400 && now.date_naive() == dt.date_naive() {
        return dt.format("%H:%M").to_string();
    }

    // This week: show day name
    if diff.num_days() < 7 {
        return dt.format("%a").to_string();  // Mon, Tue, etc.
    }

    // Older: show date
    dt.format("%d.%m.%y").to_string()
}
