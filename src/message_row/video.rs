use adw::prelude::*;
use gtk::gio;

use crate::telegram::{MediaFile, Message};
use super::helpers::scale_dimensions;
use super::menu::{show_message_menu, MenuContext};

/// Sets up an inline video message with autoplay (muted, looping).
pub fn setup_video_message(
    row: &gtk::Box,
    message: &Message,
    show_sender: bool,
    caption: &str,
    thumbnail: &Option<MediaFile>,
    video: &Option<MediaFile>,
    width: i32,
    height: i32,
    duration: i32,
    can_delete: bool,
    create_meta_box: impl Fn(&Message) -> gtk::Box,
) {
    let video_path = video.as_ref().and_then(|v| v.local_path.as_ref());
    let thumb_path = thumbnail.as_ref().and_then(|t| t.local_path.as_ref());
    let has_caption = !caption.is_empty();

    // Container for the whole video message
    let container = gtk::Box::new(gtk::Orientation::Vertical, 0);

    // Show sender name above video in groups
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

    let (scaled_w, scaled_h) = scale_dimensions(width, height, 420, 420);

    // Always show thumbnail first - playback starts on click (opens MediaViewer)
    // This prevents all videos from autoplaying and consuming resources
    if let Some(thumb_path) = thumb_path {
        // Show thumbnail with play overlay
        setup_video_thumbnail(&container, message, thumb_path, scaled_w, scaled_h, duration, has_caption, caption, &create_meta_box);
    } else if let Some(video_path) = video_path {
        // No thumbnail but video is downloaded - show first frame as thumbnail
        setup_video_thumbnail_from_video(&container, message, video_path, scaled_w, scaled_h, duration, has_caption, caption, &create_meta_box);
    } else {
        // No thumbnail either - show placeholder
        setup_video_placeholder(&container, message, duration, &create_meta_box);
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

/// Sets up a video thumbnail with play icon overlay.
fn setup_video_thumbnail(
    container: &gtk::Box,
    message: &Message,
    thumb_path: &str,
    width: i32,
    height: i32,
    duration: i32,
    has_caption: bool,
    caption: &str,
    create_meta_box: &impl Fn(&Message) -> gtk::Box,
) {
    let video_box = gtk::Box::new(gtk::Orientation::Vertical, 0);

    let bin = adw::Bin::new();
    bin.set_overflow(gtk::Overflow::Hidden);
    if has_caption {
        bin.add_css_class("photo-frame-top");
    } else {
        bin.add_css_class("photo-frame");
    }

    let overlay = gtk::Overlay::new();

    let picture = gtk::Picture::for_filename(thumb_path);
    picture.set_can_shrink(true);
    picture.set_content_fit(gtk::ContentFit::Contain);
    picture.set_size_request(width, height);

    overlay.set_child(Some(&picture));

    // Play icon overlay (center)
    let play_icon = gtk::Image::from_icon_name("media-playback-start-symbolic");
    play_icon.set_pixel_size(48);
    play_icon.add_css_class("video-play-overlay");
    play_icon.set_halign(gtk::Align::Center);
    play_icon.set_valign(gtk::Align::Center);
    overlay.add_overlay(&play_icon);

    // Duration label (bottom-left)
    let duration_label = gtk::Label::new(Some(&format_duration(duration)));
    duration_label.add_css_class("osd");
    duration_label.add_css_class("caption");
    duration_label.set_halign(gtk::Align::Start);
    duration_label.set_valign(gtk::Align::End);
    duration_label.set_margin_start(8);
    duration_label.set_margin_bottom(8);
    overlay.add_overlay(&duration_label);

    // Click handler for fullscreen (on overlay to catch clicks anywhere)
    let msg_id = message.id;
    let gesture = gtk::GestureClick::new();
    gesture.connect_released(move |gesture, _, _, _| {
        if let Some(widget) = gesture.widget() {
            widget.activate_action("win.show-media", Some(&msg_id.to_variant())).ok();
        }
    });
    overlay.add_controller(gesture);

    bin.set_child(Some(&overlay));

    if has_caption {
        video_box.append(&bin);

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
        caption_box.append(&cap_label);

        let meta_box = create_meta_box(message);
        caption_box.append(&meta_box);

        video_box.append(&caption_box);

        // Wrap in clamp to constrain max width
        let clamp = adw::Clamp::new();
        clamp.set_maximum_size(420);
        clamp.set_tightening_threshold(420);
        clamp.set_child(Some(&video_box));
        container.append(&clamp);
    } else {
        // Time overlay
        let time_overlay = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        time_overlay.set_halign(gtk::Align::End);
        time_overlay.set_valign(gtk::Align::End);
        time_overlay.add_css_class("photo-time-overlay");

        let meta_box = create_meta_box(message);
        time_overlay.append(&meta_box);

        overlay.add_overlay(&time_overlay);
        video_box.append(&bin);
        container.append(&video_box);
    }
}

/// Sets up a video thumbnail using the video file itself (shows first frame).
/// Used when thumbnail is not available but video is downloaded.
fn setup_video_thumbnail_from_video(
    container: &gtk::Box,
    message: &Message,
    video_path: &str,
    width: i32,
    height: i32,
    duration: i32,
    has_caption: bool,
    caption: &str,
    create_meta_box: &impl Fn(&Message) -> gtk::Box,
) {
    let video_box = gtk::Box::new(gtk::Orientation::Vertical, 0);

    let bin = adw::Bin::new();
    bin.set_overflow(gtk::Overflow::Hidden);
    if has_caption {
        bin.add_css_class("photo-frame-top");
    } else {
        bin.add_css_class("photo-frame");
    }

    let overlay = gtk::Overlay::new();

    // Use MediaFile to show first frame (paused)
    let file = gio::File::for_path(video_path);
    let media_file = gtk::MediaFile::for_file(&file);
    // Don't play - just show first frame
    media_file.set_muted(true);

    let picture = gtk::Picture::for_paintable(&media_file);
    picture.set_can_shrink(true);
    picture.set_content_fit(gtk::ContentFit::Contain);
    picture.set_size_request(width, height);

    overlay.set_child(Some(&picture));

    // Store media_file to prevent it from being dropped
    unsafe { bin.set_data("media_file", media_file); }

    // Play icon overlay (center)
    let play_icon = gtk::Image::from_icon_name("media-playback-start-symbolic");
    play_icon.set_pixel_size(48);
    play_icon.add_css_class("video-play-overlay");
    play_icon.set_halign(gtk::Align::Center);
    play_icon.set_valign(gtk::Align::Center);
    overlay.add_overlay(&play_icon);

    // Duration label (bottom-left)
    let duration_label = gtk::Label::new(Some(&format_duration(duration)));
    duration_label.add_css_class("osd");
    duration_label.add_css_class("caption");
    duration_label.set_halign(gtk::Align::Start);
    duration_label.set_valign(gtk::Align::End);
    duration_label.set_margin_start(8);
    duration_label.set_margin_bottom(8);
    overlay.add_overlay(&duration_label);

    // Click handler for fullscreen
    let msg_id = message.id;
    let gesture = gtk::GestureClick::new();
    gesture.connect_released(move |gesture, _, _, _| {
        if let Some(widget) = gesture.widget() {
            widget.activate_action("win.show-media", Some(&msg_id.to_variant())).ok();
        }
    });
    overlay.add_controller(gesture);

    bin.set_child(Some(&overlay));

    if has_caption {
        video_box.append(&bin);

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
        caption_box.append(&cap_label);

        let meta_box = create_meta_box(message);
        caption_box.append(&meta_box);

        video_box.append(&caption_box);

        let clamp = adw::Clamp::new();
        clamp.set_maximum_size(420);
        clamp.set_tightening_threshold(420);
        clamp.set_child(Some(&video_box));
        container.append(&clamp);
    } else {
        let time_overlay = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        time_overlay.set_halign(gtk::Align::End);
        time_overlay.set_valign(gtk::Align::End);
        time_overlay.add_css_class("photo-time-overlay");

        let meta_box = create_meta_box(message);
        time_overlay.append(&meta_box);

        overlay.add_overlay(&time_overlay);
        video_box.append(&bin);
        container.append(&video_box);
    }
}

/// Sets up a placeholder for video without thumbnail.
fn setup_video_placeholder(
    container: &gtk::Box,
    message: &Message,
    duration: i32,
    create_meta_box: &impl Fn(&Message) -> gtk::Box,
) {
    let bubble = gtk::Box::new(gtk::Orientation::Vertical, 4);
    bubble.add_css_class("message-bubble");
    if message.is_outgoing {
        bubble.add_css_class("outgoing");
    } else {
        bubble.add_css_class("incoming");
    }

    let label = gtk::Label::new(Some(&format!("Video ({})", format_duration(duration))));
    label.set_halign(gtk::Align::Start);
    bubble.append(&label);

    let meta_box = create_meta_box(message);
    bubble.append(&meta_box);

    container.append(&bubble);
}

/// Formats duration in seconds to M:SS format.
fn format_duration(seconds: i32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}
