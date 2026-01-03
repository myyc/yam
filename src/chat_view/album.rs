use adw::prelude::*;

use crate::telegram::{Message, MessageContent, MessageStatus};
use super::helpers::scale_dimensions;

/// Info extracted from a photo or video message for album display.
struct AlbumMediaInfo {
    is_video: bool,
    display_path: Option<String>,
    width: i32,
    height: i32,
    duration: Option<i32>,
    message_id: i64,
}

/// Extracts media info from a message (works for both Photo and Video).
fn extract_media_info(msg: &Message) -> Option<AlbumMediaInfo> {
    match &msg.content {
        MessageContent::Photo { thumbnail, photo, width, height, .. } => {
            let display_path = photo.as_ref()
                .and_then(|p| p.local_path.clone())
                .or_else(|| thumbnail.as_ref().and_then(|t| t.local_path.clone()));
            Some(AlbumMediaInfo {
                is_video: false,
                display_path,
                width: *width,
                height: *height,
                duration: None,
                message_id: msg.id,
            })
        }
        MessageContent::Video { thumbnail, video, width, height, duration, .. } => {
            // For videos, prefer thumbnail for album display (full video plays on click)
            let display_path = thumbnail.as_ref()
                .and_then(|t| t.local_path.clone())
                .or_else(|| video.as_ref().and_then(|v| v.local_path.clone()));
            Some(AlbumMediaInfo {
                is_video: true,
                display_path,
                width: *width,
                height: *height,
                duration: Some(*duration),
                message_id: msg.id,
            })
        }
        _ => None,
    }
}

/// Creates a media widget for album display (photo or video thumbnail with play icon).
fn create_media_widget(info: &AlbumMediaInfo, width: i32, height: i32) -> gtk::Widget {
    let Some(path) = info.display_path.as_ref() else {
        // No path available - show placeholder
        let label = gtk::Label::new(Some(if info.is_video { "🎬" } else { "📷" }));
        return label.upcast();
    };

    let bin = adw::Bin::new();
    bin.set_overflow(gtk::Overflow::Hidden);
    bin.add_css_class("photo-frame");

    if info.is_video {
        // Video: show thumbnail with play icon overlay
        let overlay = gtk::Overlay::new();

        let picture = gtk::Picture::for_filename(path);
        picture.set_can_shrink(true);
        picture.set_content_fit(gtk::ContentFit::Cover);
        picture.set_size_request(width, height);
        overlay.set_child(Some(&picture));

        // Play icon
        let play_icon = gtk::Image::from_icon_name("media-playback-start-symbolic");
        play_icon.set_pixel_size(32);
        play_icon.add_css_class("video-play-overlay");
        play_icon.set_halign(gtk::Align::Center);
        play_icon.set_valign(gtk::Align::Center);
        overlay.add_overlay(&play_icon);

        // Duration label (bottom-left)
        if let Some(duration) = info.duration {
            let duration_label = gtk::Label::new(Some(&format_duration(duration)));
            duration_label.add_css_class("osd");
            duration_label.add_css_class("caption");
            duration_label.set_halign(gtk::Align::Start);
            duration_label.set_valign(gtk::Align::End);
            duration_label.set_margin_start(4);
            duration_label.set_margin_bottom(4);
            overlay.add_overlay(&duration_label);
        }

        // Click handler (on overlay to catch clicks anywhere)
        let msg_id = info.message_id;
        let gesture = gtk::GestureClick::new();
        gesture.connect_released(move |gesture, _, _, _| {
            if let Some(widget) = gesture.widget() {
                widget.activate_action("win.show-media", Some(&msg_id.to_variant())).ok();
            }
        });
        overlay.add_controller(gesture);

        bin.set_child(Some(&overlay));
    } else {
        // Photo: simple picture
        let picture = gtk::Picture::for_filename(path);
        picture.set_can_shrink(true);
        picture.set_content_fit(gtk::ContentFit::Cover);
        picture.set_size_request(width, height);

        // Click handler
        let msg_id = info.message_id;
        let gesture = gtk::GestureClick::new();
        gesture.connect_released(move |gesture, _, _, _| {
            if let Some(widget) = gesture.widget() {
                widget.activate_action("win.show-media", Some(&msg_id.to_variant())).ok();
            }
        });
        picture.add_controller(gesture);

        bin.set_child(Some(&picture));
    }

    bin.upcast()
}

/// Formats duration in seconds to M:SS format.
fn format_duration(seconds: i32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// Creates a mosaic widget for album messages (multiple photos/videos grouped together).
pub fn create_album_mosaic(messages: &[Message], is_group: bool) -> gtk::Box {
    let container = gtk::Box::new(gtk::Orientation::Vertical, 0);
    container.set_margin_top(4);
    container.set_margin_bottom(4);

    // Use first message for alignment and sender info
    let first_msg = &messages[0];
    if first_msg.is_outgoing {
        container.set_halign(gtk::Align::End);
    } else {
        container.set_halign(gtk::Align::Start);
    }

    // Show sender name in groups
    if is_group && !first_msg.is_outgoing {
        let sender_label = gtk::Label::new(Some(&first_msg.sender_name));
        sender_label.set_halign(gtk::Align::Start);
        sender_label.add_css_class("sender-name");
        sender_label.add_css_class("caption");
        sender_label.set_margin_bottom(4);
        container.append(&sender_label);
    }

    // Extract media info from all messages
    let media_items: Vec<_> = messages.iter()
        .filter_map(|msg| extract_media_info(msg))
        .collect();

    let count = media_items.len();
    let max_width = 420;

    // Create mosaic layout based on media count
    let mosaic = match count {
        0 => {
            gtk::Label::new(Some("Album")).upcast()
        }
        1 => {
            create_single_media(&media_items[0], max_width)
        }
        2 => {
            create_two_media_mosaic(&media_items[0], &media_items[1], max_width)
        }
        3 => {
            create_three_media_mosaic(&media_items[0], &media_items[1], &media_items[2], max_width)
        }
        _ => {
            create_grid_mosaic(&media_items, max_width)
        }
    };

    container.append(&mosaic);

    // Time and status from last message
    let last_msg = messages.last().unwrap();
    let meta_box = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    meta_box.set_halign(gtk::Align::End);
    meta_box.set_margin_top(4);
    meta_box.set_margin_end(8);

    use chrono::{Local, TimeZone};
    let time_str = Local.timestamp_opt(last_msg.date, 0)
        .single()
        .map(|dt| dt.format("%H:%M").to_string())
        .unwrap_or_default();
    let time_label = gtk::Label::new(Some(&time_str));
    time_label.add_css_class("dim-label");
    time_label.add_css_class("caption");
    meta_box.append(&time_label);

    if last_msg.is_outgoing {
        let status_label = gtk::Label::new(Some(match last_msg.status {
            MessageStatus::Sending => "⏳",
            MessageStatus::Sent => "✓",
            MessageStatus::Delivered => "✓✓",
            MessageStatus::Read => "✓✓",
            MessageStatus::Failed => "⚠",
        }));
        if last_msg.status == MessageStatus::Read {
            status_label.add_css_class("accent");
        } else {
            status_label.add_css_class("dim-label");
        }
        meta_box.append(&status_label);
    }

    container.append(&meta_box);
    container
}

fn create_single_media(info: &AlbumMediaInfo, max_width: i32) -> gtk::Widget {
    let (w, h) = scale_dimensions(info.width, info.height, max_width, max_width);
    create_media_widget(info, w, h)
}

fn create_two_media_mosaic(info1: &AlbumMediaInfo, info2: &AlbumMediaInfo, max_width: i32) -> gtk::Widget {
    let hbox = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    let half_width = (max_width - 2) / 2;

    for info in [info1, info2] {
        let (w, h) = scale_dimensions(info.width, info.height, half_width, half_width);
        let widget = create_media_widget(info, w, h);
        hbox.append(&widget);
    }

    hbox.upcast()
}

fn create_three_media_mosaic(info1: &AlbumMediaInfo, info2: &AlbumMediaInfo, info3: &AlbumMediaInfo, max_width: i32) -> gtk::Widget {
    let hbox = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    let large_width = (max_width * 2) / 3;
    let small_width = max_width - large_width - 2;

    // Large media on left
    let (w, h) = scale_dimensions(info1.width, info1.height, large_width, large_width);
    let widget = create_media_widget(info1, w, h);
    hbox.append(&widget);

    // Two small media stacked on right
    let vbox = gtk::Box::new(gtk::Orientation::Vertical, 2);
    let small_height = (large_width - 2) / 2;

    for info in [info2, info3] {
        let (w, h) = scale_dimensions(info.width, info.height, small_width, small_height);
        let widget = create_media_widget(info, w, h);
        vbox.append(&widget);
    }
    hbox.append(&vbox);

    hbox.upcast()
}

fn create_grid_mosaic(items: &[AlbumMediaInfo], max_width: i32) -> gtk::Widget {
    let grid = gtk::Grid::new();
    grid.set_row_spacing(2);
    grid.set_column_spacing(2);

    let cell_size = (max_width - 2) / 2;

    for (i, info) in items.iter().take(4).enumerate() {
        let (w, h) = scale_dimensions(info.width, info.height, cell_size, cell_size);
        let widget = create_media_widget(info, w, h);

        let row = (i / 2) as i32;
        let col = (i % 2) as i32;
        grid.attach(&widget, col, row, 1, 1);
    }

    grid.upcast()
}
