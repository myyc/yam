use adw::prelude::*;

use crate::telegram::{MediaFile, Message};
use super::helpers::scale_dimensions;
use super::menu::{show_message_menu, MenuContext};

/// Sets up a photo message with Telegram-style layout (no bubble, rounded corners).
pub fn setup_photo_message(
    row: &gtk::Box,
    message: &Message,
    show_sender: bool,
    caption: &str,
    thumbnail: &Option<MediaFile>,
    photo: &Option<MediaFile>,
    width: i32,
    height: i32,
    can_delete: bool,
    create_meta_box: impl Fn(&Message) -> gtk::Box,
) {
    let full_path: Option<String> = photo.as_ref()
        .and_then(|p| p.local_path.as_ref())
        .cloned();
    let thumb_path = thumbnail.as_ref().and_then(|t| t.local_path.as_ref());
    let display_path: Option<&str> = full_path.as_ref().map(|s| s.as_str()).or(thumb_path.map(|x| x.as_str()));

    let has_caption = !caption.is_empty();

    // Container for the whole photo message
    let container = gtk::Box::new(gtk::Orientation::Vertical, 0);

    // Show sender name above photo in groups (clickable to open user info)
    if show_sender && !message.is_outgoing {
        let sender_label = gtk::Label::new(Some(&message.sender_name));
        sender_label.set_halign(gtk::Align::Start);
        sender_label.add_css_class("sender-name");
        sender_label.add_css_class("caption");
        sender_label.add_css_class("clickable");
        sender_label.set_cursor_from_name(Some("pointer"));
        sender_label.set_margin_bottom(4);

        let sender_id = message.sender_id;
        let gesture = gtk::GestureClick::new();
        gesture.connect_released(move |gesture, _, _, _| {
            if let Some(widget) = gesture.widget() {
                widget.activate_action("chat.show-user-info", Some(&sender_id.to_variant())).ok();
            }
        });
        sender_label.add_controller(gesture);

        container.append(&sender_label);
    }

    if let Some(path) = display_path {
        let (w, h) = scale_dimensions(width, height, 420, 420);

        if has_caption {
            // Photo with caption: photo on top, caption bubble below
            // Wrap in clamp to constrain max width
            let clamp = adw::Clamp::new();
            clamp.set_maximum_size(420);
            clamp.set_tightening_threshold(420);

            let photo_box = gtk::Box::new(gtk::Orientation::Vertical, 0);

            // Wrap picture in bin for rounded corners (overflow clipping)
            let photo_bin = adw::Bin::new();
            photo_bin.set_overflow(gtk::Overflow::Hidden);
            photo_bin.add_css_class("photo-frame-top");

            let picture = gtk::Picture::for_filename(path);
            picture.set_can_shrink(true);
            picture.set_content_fit(gtk::ContentFit::Contain);
            picture.add_css_class("message-photo");
            picture.set_size_request(w, h);

            // Click handler for fullscreen
            let msg_id = message.id;
            let gesture = gtk::GestureClick::new();
            gesture.connect_released(move |gesture, _, _, _| {
                if let Some(widget) = gesture.widget() {
                    widget.activate_action("win.show-media", Some(&msg_id.to_variant())).ok();
                }
            });
            picture.add_controller(gesture);

            photo_bin.set_child(Some(&picture));
            photo_box.append(&photo_bin);

            // Caption bubble at bottom
            let caption_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
            caption_box.add_css_class("photo-caption-bubble");
            if message.is_outgoing {
                caption_box.add_css_class("outgoing");
            } else {
                caption_box.add_css_class("incoming");
            }

            let cap_label = gtk::Label::new(Some(caption));
            cap_label.set_wrap(true);
            cap_label.set_halign(gtk::Align::Start);
            // cap_label.set_selectable(true);
            caption_box.append(&cap_label);

            // Time and status in caption area
            let meta_box = create_meta_box(message);
            caption_box.append(&meta_box);

            photo_box.append(&caption_box);
            clamp.set_child(Some(&photo_box));
            container.append(&clamp);
        } else {
            // Photo without caption: rounded photo with time overlay
            // Use adw::Bin as clipping container for rounded corners
            let bin = adw::Bin::new();
            bin.set_overflow(gtk::Overflow::Hidden);
            bin.add_css_class("photo-frame");

            let overlay = gtk::Overlay::new();

            let picture = gtk::Picture::for_filename(path);
            picture.set_can_shrink(true);
            picture.set_content_fit(gtk::ContentFit::Contain);
            picture.add_css_class("message-photo");
            picture.set_size_request(w, h);

            // Click handler for fullscreen
            let msg_id = message.id;
            let gesture = gtk::GestureClick::new();
            gesture.connect_released(move |gesture, _, _, _| {
                if let Some(widget) = gesture.widget() {
                    widget.activate_action("win.show-media", Some(&msg_id.to_variant())).ok();
                }
            });
            picture.add_controller(gesture);

            overlay.set_child(Some(&picture));

            // Time/status overlay at bottom
            let time_overlay = gtk::Box::new(gtk::Orientation::Horizontal, 4);
            time_overlay.set_halign(gtk::Align::End);
            time_overlay.set_valign(gtk::Align::End);
            time_overlay.add_css_class("photo-time-overlay");

            let meta_box = create_meta_box(message);
            time_overlay.append(&meta_box);

            overlay.add_overlay(&time_overlay);

            bin.set_child(Some(&overlay));
            container.append(&bin);
        }
    } else {
        // Photo not downloaded yet - show placeholder in bubble style
        let bubble = gtk::Box::new(gtk::Orientation::Vertical, 4);
        bubble.add_css_class("message-bubble");
        if message.is_outgoing {
            bubble.add_css_class("outgoing");
        } else {
            bubble.add_css_class("incoming");
        }

        let label = gtk::Label::new(Some("📷 Loading..."));
        label.set_halign(gtk::Align::Start);
        bubble.append(&label);

        let meta_box = create_meta_box(message);
        bubble.append(&meta_box);

        container.append(&bubble);
    }

    row.append(&container);

    // Context menu
    let gesture = gtk::GestureClick::new();
    gesture.set_button(3);
    let container_clone = container.clone();
    let is_outgoing = message.is_outgoing;
    let msg_id = message.id;
    let message_text = message.content.preview();
    gesture.connect_released(move |_, _, x, y| {
        show_message_menu(&container_clone, x, y, MenuContext {
            is_outgoing,
            message_id: msg_id,
            message_text: message_text.clone(),
            can_delete,
        });
    });
    container.add_controller(gesture);
}
