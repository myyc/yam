use adw::prelude::*;
use gtk::glib;

use crate::telegram::{Message, MessageContent, MessageStatus};
use super::helpers::scale_dimensions;
use super::menu::{show_message_menu, MenuContext};
use super::preview::{create_forward_header, create_reply_preview, create_web_page_preview};
use super::GroupPosition;

/// Sets up a standard bubble message (text, video, animation, document, etc).
pub fn setup_bubble_message(
    row: &gtk::Box,
    message: &Message,
    show_sender: bool,
    group_pos: GroupPosition,
    can_delete: bool,
) {
    let bubble = gtk::Box::new(gtk::Orientation::Vertical, 2);
    bubble.add_css_class("message-bubble");

    // Add group position class for border radius styling
    match group_pos {
        GroupPosition::Single => bubble.add_css_class("group-single"),
        GroupPosition::First => bubble.add_css_class("group-first"),
        GroupPosition::Middle => bubble.add_css_class("group-middle"),
        GroupPosition::Last => bubble.add_css_class("group-last"),
    }

    if message.is_outgoing {
        bubble.add_css_class("outgoing");
    } else {
        bubble.add_css_class("incoming");

        // Show sender name only on first message of a group
        let show_name = show_sender && matches!(group_pos, GroupPosition::Single | GroupPosition::First);
        if show_name {
            let sender_label = gtk::Label::new(Some(&message.sender_name));
            sender_label.set_halign(gtk::Align::Start);
            sender_label.add_css_class("sender-name");
            sender_label.add_css_class("caption");
            sender_label.add_css_class("clickable");
            sender_label.set_cursor_from_name(Some("pointer"));

            let sender_id = message.sender_id;
            let gesture = gtk::GestureClick::new();
            gesture.connect_released(move |gesture, _, _, _| {
                if let Some(widget) = gesture.widget() {
                    widget.activate_action("chat.show-user-info", Some(&sender_id.to_variant())).ok();
                }
            });
            sender_label.add_controller(gesture);

            bubble.append(&sender_label);
        }
    }

    // Forward header (if this is a forwarded message)
    if let Some(ref forward_info) = message.forward_info {
        let forward_box = create_forward_header(forward_info);
        bubble.append(&forward_box);
    }

    // Reply preview (if replying to another message)
    if let Some(ref reply_info) = message.reply_info {
        let reply_box = create_reply_preview(reply_info);
        bubble.append(&reply_box);
    }

    // Message content (without inline timestamp)
    // Note: Video is handled separately in video.rs with inline playback
    match &message.content {
        MessageContent::Animation { caption, thumbnail, width, height, .. } => {
            setup_animation_content(&bubble, caption, thumbnail, *width, *height);
        }
        // Text-based content (including any Videos that somehow reach here)
        content => {
            setup_text_content(&bubble, content, &message.web_page, message.is_outgoing);
        }
    }

    // Wrap bubble in clamp to limit max width
    let clamp = adw::Clamp::new();
    clamp.set_maximum_size(420);
    clamp.set_tightening_threshold(420);
    clamp.set_child(Some(&bubble));

    // Create external meta box (timestamp + checks)
    let meta_box = create_external_meta(message);
    meta_box.set_valign(gtk::Align::End);

    // Layout: outgoing = [meta][bubble], incoming = [bubble][meta]
    if message.is_outgoing {
        row.append(&meta_box);
        row.append(&clamp);
    } else {
        row.append(&clamp);
        row.append(&meta_box);
    }

    // Context menu on right-click
    let gesture = gtk::GestureClick::new();
    gesture.set_button(3);
    let bubble_clone = bubble.clone();
    let is_outgoing = message.is_outgoing;
    let msg_id = message.id;
    let message_text = message.content.preview();
    gesture.connect_released(move |_, _, x, y| {
        show_message_menu(&bubble_clone, x, y, MenuContext {
            is_outgoing,
            message_id: msg_id,
            message_text: message_text.clone(),
            can_delete,
        });
    });
    bubble.add_controller(gesture);
}

fn setup_animation_content(
    bubble: &gtk::Box,
    caption: &str,
    thumbnail: &Option<crate::telegram::MediaFile>,
    width: i32,
    height: i32,
) {
    if let Some(thumb_path) = thumbnail.as_ref().and_then(|t| t.local_path.as_ref()) {
        let picture = gtk::Picture::for_filename(thumb_path);
        picture.set_can_shrink(true);
        picture.set_content_fit(gtk::ContentFit::Contain);
        let (w, h) = scale_dimensions(width, height, 420, 420);
        picture.set_size_request(w, h);
        bubble.append(&picture);
    } else {
        let label = gtk::Label::new(Some("GIF"));
        label.set_halign(gtk::Align::Start);
        bubble.append(&label);
    }

    if !caption.is_empty() {
        let cap_label = gtk::Label::new(Some(caption));
        cap_label.set_wrap(true);
        cap_label.set_halign(gtk::Align::Start);
        bubble.append(&cap_label);
    }
}

fn setup_text_content(
    bubble: &gtk::Box,
    content: &MessageContent,
    web_page: &Option<crate::telegram::WebPagePreview>,
    is_outgoing: bool,
) {
    // Get markup - FormattedText uses to_markup(), others need escaping
    let markup = match content {
        MessageContent::Text { text } => text.to_markup(),
        MessageContent::Document { file_name, .. } => {
            glib::markup_escape_text(&format!("📎 {}", file_name)).to_string()
        }
        MessageContent::Voice { duration, .. } => {
            glib::markup_escape_text(&format!("🎤 Voice ({} sec)", duration)).to_string()
        }
        MessageContent::VideoNote { duration } => {
            glib::markup_escape_text(&format!("📹 Video message ({} sec)", duration)).to_string()
        }
        MessageContent::Audio { caption } => {
            let text = if caption.is_empty() { "🎵 Audio".to_string() } else { format!("🎵 {}", caption) };
            glib::markup_escape_text(&text).to_string()
        }
        MessageContent::Location { .. } => "📍 Location".to_string(),
        MessageContent::Contact { first_name, last_name, .. } => {
            glib::markup_escape_text(&format!("👤 Contact: {} {}", first_name, last_name)).to_string()
        }
        MessageContent::Poll { question } => {
            glib::markup_escape_text(&format!("📊 Poll: {}", question)).to_string()
        }
        MessageContent::Unsupported { type_name } => {
            glib::markup_escape_text(&format!("[{}]", type_name)).to_string()
        }
        _ => "Message".to_string(),
    };

    let text_label = gtk::Label::new(None);
    text_label.set_markup(&markup);
    text_label.set_wrap(true);
    text_label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    text_label.set_halign(gtk::Align::Fill);
    text_label.set_valign(gtk::Align::Start);
    text_label.set_xalign(0.0);
    // Disable text selection to prevent default GTK context menu
    // text_label.set_selectable(true);
    text_label.add_css_class("message-text");

    // Handle link clicks
    text_label.connect_activate_link(|_, uri| {
        if uri.starts_with("mention:") {
            let username = uri.strip_prefix("mention:").unwrap_or("");
            let _ = open::that(format!("https://t.me/{}", username));
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });

    bubble.append(&text_label);

    // Web page preview (for text messages with links)
    if let Some(ref web_page) = web_page {
        let preview_box = create_web_page_preview(web_page, is_outgoing);
        bubble.append(&preview_box);
    }
}

/// Creates the time and status meta box.
pub fn create_meta_box(message: &Message) -> gtk::Box {
    // Container: content sits at left, variable space on right
    let meta_box = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    meta_box.set_hexpand(true);
    // No halign - defaults to Fill, inner content starts from left

    // View count for channel posts
    if let Some(views) = message.view_count {
        let view_label = gtk::Label::new(Some(&format_view_count(views)));
        view_label.add_css_class("caption");
        view_label.add_css_class("dim-label");
        meta_box.append(&view_label);
    }

    // Timestamp: fixed width, text right-aligned
    use chrono::{Local, TimeZone};
    let time_str = Local.timestamp_opt(message.date, 0)
        .single()
        .map(|dt| dt.format("%H:%M").to_string())
        .unwrap_or_default();
    let time_label = gtk::Label::new(Some(&time_str));
    time_label.add_css_class("caption");
    time_label.set_xalign(1.0);
    time_label.set_width_request(36);
    meta_box.append(&time_label);

    if message.is_outgoing {
        // Checkmark: left-aligned in fixed-width box
        let status_box = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        status_box.set_size_request(16, -1);
        status_box.set_hexpand(false);

        match message.status {
            MessageStatus::Sending => {
                let icon = gtk::Image::from_icon_name("alarm-symbolic");
                icon.set_pixel_size(12);
                status_box.append(&icon);
            }
            MessageStatus::Sent => {
                let label = gtk::Label::new(Some("✓"));
                label.add_css_class("message-status");
                status_box.append(&label);
            }
            MessageStatus::Delivered | MessageStatus::Read => {
                let is_read = message.status == MessageStatus::Read;
                let back = gtk::Label::new(Some("✓"));
                back.add_css_class("check-back");
                let front = gtk::Label::new(Some("✓"));
                front.add_css_class("check-front");
                if is_read {
                    back.add_css_class("read");
                    front.add_css_class("read");
                }
                status_box.append(&back);
                status_box.append(&front);
                status_box.add_css_class("double-check");
            }
            MessageStatus::Failed => {
                let icon = gtk::Image::from_icon_name("dialog-error-symbolic");
                icon.set_pixel_size(12);
                icon.add_css_class("error");
                status_box.append(&icon);
            }
        };

        meta_box.append(&status_box);
    }

    meta_box
}

/// Creates external meta box (timestamp + checks) that sits outside the bubble.
/// For outgoing: [checks][timestamp] to the left of bubble
/// For incoming: [timestamp] to the right of bubble
fn create_external_meta(message: &Message) -> gtk::Box {
    let meta_box = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    meta_box.add_css_class("external-meta");
    meta_box.add_css_class("caption");
    meta_box.set_margin_start(6);
    meta_box.set_margin_end(6);

    // Timestamp
    use chrono::{Local, TimeZone};
    let time_str = Local.timestamp_opt(message.date, 0)
        .single()
        .map(|dt| dt.format("%H:%M").to_string())
        .unwrap_or_default();
    let time_label = gtk::Label::new(Some(&time_str));
    time_label.add_css_class("dim-label");

    if message.is_outgoing {
        // Outgoing: [checks][timestamp]
        let status_widget = create_status_widget(message);
        meta_box.append(&status_widget);
        meta_box.append(&time_label);
    } else {
        // Incoming: [timestamp]
        meta_box.append(&time_label);
    }

    meta_box
}

/// Creates the status widget (checkmarks/icon) for a message.
fn create_status_widget(message: &Message) -> gtk::Widget {
    match message.status {
        MessageStatus::Sending => {
            let icon = gtk::Image::from_icon_name("alarm-symbolic");
            icon.set_pixel_size(12);
            icon.add_css_class("dim-label");
            icon.upcast()
        }
        MessageStatus::Sent => {
            let label = gtk::Label::new(Some("✓"));
            label.add_css_class("dim-label");
            label.upcast()
        }
        MessageStatus::Delivered => {
            let container = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            container.add_css_class("double-check");
            let back = gtk::Label::new(Some("✓"));
            back.add_css_class("check-back");
            back.add_css_class("dim-label");
            let front = gtk::Label::new(Some("✓"));
            front.add_css_class("check-front");
            front.add_css_class("dim-label");
            container.append(&back);
            container.append(&front);
            container.upcast()
        }
        MessageStatus::Read => {
            let container = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            container.add_css_class("double-check");
            let back = gtk::Label::new(Some("✓"));
            back.add_css_class("check-back");
            back.add_css_class("read");
            let front = gtk::Label::new(Some("✓"));
            front.add_css_class("check-front");
            front.add_css_class("read");
            container.append(&back);
            container.append(&front);
            container.upcast()
        }
        MessageStatus::Failed => {
            let icon = gtk::Image::from_icon_name("dialog-error-symbolic");
            icon.set_pixel_size(12);
            icon.add_css_class("error");
            icon.upcast()
        }
    }
}

/// Creates Telegram-style overlapping double checkmarks.
fn create_double_check(is_read: bool) -> gtk::Widget {
    let container = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    container.add_css_class("status-container");
    container.add_css_class("double-check");
    if is_read {
        container.add_css_class("read");
    }

    // Back check (partially visible behind front check)
    let back_check = gtk::Label::new(Some("✓"));
    back_check.add_css_class("check-back");

    // Front check (overlapping)
    let front_check = gtk::Label::new(Some("✓"));
    front_check.add_css_class("check-front");

    container.append(&back_check);
    container.append(&front_check);

    container.upcast()
}

/// Formats a view count in a compact way (e.g., "1.2K", "5.3M").
fn format_view_count(views: i32) -> String {
    if views >= 1_000_000 {
        format!("{:.1}M views", views as f64 / 1_000_000.0)
    } else if views >= 1_000 {
        format!("{:.1}K views", views as f64 / 1_000.0)
    } else {
        format!("{} views", views)
    }
}
