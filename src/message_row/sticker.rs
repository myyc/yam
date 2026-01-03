use adw::prelude::*;
use gtk::gio;
use std::rc::Rc;

use crate::lottie_renderer::LottiePlayer;
use crate::telegram::{MediaFile, Message};
use super::menu::{show_message_menu, MenuContext};

/// Standard sticker display size in chat messages
pub const STICKER_SIZE: i32 = 200;

/// Sets up a sticker message (displayed outside bubble, larger).
pub fn setup_sticker_message(
    row: &gtk::Box,
    message: &Message,
    show_sender: bool,
    emoji: &str,
    thumbnail: &Option<MediaFile>,
    sticker: &Option<MediaFile>,
    width: i32,
    height: i32,
    can_delete: bool,
    create_meta_box: impl Fn(&Message) -> gtk::Box,
) {
    let container = gtk::Box::new(gtk::Orientation::Vertical, 0);

    // Show sender name above sticker in groups (clickable to open user info)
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

    let mut shown = false;

    // Calculate scaled dimensions maintaining aspect ratio
    let (scaled_w, scaled_h) = if width > 0 && height > 0 {
        let ratio = (width as f64) / (height as f64);
        if width >= height {
            (STICKER_SIZE, (STICKER_SIZE as f64 / ratio) as i32)
        } else {
            ((STICKER_SIZE as f64 * ratio) as i32, STICKER_SIZE)
        }
    } else {
        (STICKER_SIZE, STICKER_SIZE)
    };

    // Container for sticker content - let children determine size
    let sticker_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    sticker_box.set_hexpand(false);
    sticker_box.set_vexpand(false);

    // First try animated sticker (.tgs file - Lottie format)
    let tgs_path = sticker.as_ref()
        .and_then(|s| s.local_path.as_ref())
        .filter(|p| p.ends_with(".tgs"));

    if let Some(path) = tgs_path {
        if std::path::Path::new(path).exists() {
            // Create player with exact render size to prevent flash
            let player = LottiePlayer::new_with_size(scaled_w as usize, scaled_h as usize);
            if player.load_tgs(path) {
                sticker_box.append(player.picture());

                // Animate on hover only to avoid overloading the main thread
                let motion = gtk::EventControllerMotion::new();
                let player_enter = Rc::clone(&player);
                motion.connect_enter(move |_, _, _| {
                    player_enter.play();
                });
                let player_leave = Rc::clone(&player);
                motion.connect_leave(move |_| {
                    player_leave.stop();
                });
                sticker_box.add_controller(motion);

                unsafe {
                    sticker_box.set_data("lottie_player", player);
                }
                shown = true;
            }
        }
    }

    // Try webm video sticker
    if !shown {
        let webm_path = sticker.as_ref()
            .and_then(|s| s.local_path.as_ref())
            .filter(|p| p.ends_with(".webm"));

        if let Some(video_path) = webm_path {
            if std::path::Path::new(video_path).exists() {
                let file = gio::File::for_path(video_path);
                let media_file = gtk::MediaFile::for_file(&file);
                media_file.set_loop(true);
                media_file.play();

                // Use a fixed-size frame to constrain the video
                let video_frame = gtk::AspectFrame::new(0.5, 0.5, scaled_w as f32 / scaled_h as f32, false);
                video_frame.set_size_request(scaled_w, scaled_h);

                let picture = gtk::Picture::for_paintable(&media_file);
                picture.set_can_shrink(true);
                picture.set_content_fit(gtk::ContentFit::Contain);

                video_frame.set_child(Some(&picture));
                sticker_box.append(&video_frame);

                // Keep media_file alive
                unsafe {
                    sticker_box.set_data("webm_media_file", media_file);
                }
                shown = true;
            }
        }
    }

    // Try static sticker or thumbnail
    if !shown {
        let image_path = sticker.as_ref()
            .and_then(|s| s.local_path.as_ref())
            .filter(|p| !p.ends_with(".tgs") && !p.ends_with(".webm"))
            .or_else(|| thumbnail.as_ref().and_then(|t| t.local_path.as_ref()));

        if let Some(path) = image_path {
            if std::path::Path::new(path).exists() {
                // Scale pixbuf to target size (preserve_aspect_ratio=true)
                if let Ok(pixbuf) = gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(
                    path, scaled_w, scaled_h, true
                ) {
                    let texture = gtk::gdk::Texture::for_pixbuf(&pixbuf);
                    let picture = gtk::Picture::for_paintable(&texture);
                    // Don't allow shrinking - display at natural pixbuf size
                    picture.set_can_shrink(false);
                    sticker_box.append(&picture);
                    shown = true;
                }
            }
        }
    }

    if !shown {
        // Show emoji as fallback
        let label = gtk::Label::new(Some(emoji));
        label.add_css_class("sticker-emoji");
        label.set_halign(gtk::Align::Center);
        label.set_markup(&format!("<span size='xx-large'>{}</span>", emoji));
        sticker_box.append(&label);
    }

    container.append(&sticker_box);

    // Time overlay at bottom right
    let time_box = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    time_box.set_halign(gtk::Align::End);
    time_box.set_margin_top(2);
    let meta_box = create_meta_box(message);
    time_box.append(&meta_box);
    container.append(&time_box);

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
