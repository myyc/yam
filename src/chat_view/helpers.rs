use adw::prelude::*;

use crate::message_row::GroupPosition;
use crate::telegram::Message;

/// Time threshold for grouping messages (in seconds)
pub const GROUP_TIME_THRESHOLD: i64 = 60;

pub fn scale_dimensions(width: i32, height: i32, max_width: i32, max_height: i32) -> (i32, i32) {
    if width <= 0 || height <= 0 {
        return (max_width, max_height);
    }

    let width_ratio = max_width as f64 / width as f64;
    let height_ratio = max_height as f64 / height as f64;
    let ratio = width_ratio.min(height_ratio).min(1.0);

    let new_width = (width as f64 * ratio) as i32;
    let new_height = (height as f64 * ratio) as i32;

    (new_width.max(50), new_height.max(50))
}

pub fn create_attach_menu_item(label: &str, icon_name: &str) -> gtk::Button {
    let btn = gtk::Button::new();
    btn.add_css_class("flat");

    let content = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    content.set_margin_start(8);
    content.set_margin_end(8);
    content.set_margin_top(8);
    content.set_margin_bottom(8);

    let icon = gtk::Image::from_icon_name(icon_name);
    let lbl = gtk::Label::new(Some(label));
    lbl.set_hexpand(true);
    lbl.set_halign(gtk::Align::Start);

    content.append(&icon);
    content.append(&lbl);
    btn.set_child(Some(&content));
    btn
}

/// Determines if two messages should be grouped together.
pub fn should_group(msg1: &Message, msg2: &Message) -> bool {
    // Same sender
    if msg1.sender_id != msg2.sender_id {
        return false;
    }
    // Same direction
    if msg1.is_outgoing != msg2.is_outgoing {
        return false;
    }
    // Close in time
    let time_diff = (msg1.date - msg2.date).abs();
    time_diff <= GROUP_TIME_THRESHOLD
}

/// Computes the group position for a message based on its neighbors.
pub fn compute_group_position(
    msg: &Message,
    prev: Option<&Message>,
    next: Option<&Message>,
) -> GroupPosition {
    let groups_with_prev = prev.map(|p| should_group(msg, p)).unwrap_or(false);
    let groups_with_next = next.map(|n| should_group(msg, n)).unwrap_or(false);

    match (groups_with_prev, groups_with_next) {
        (false, false) => GroupPosition::Single,
        (false, true) => GroupPosition::First,
        (true, true) => GroupPosition::Middle,
        (true, false) => GroupPosition::Last,
    }
}

/// Checks if a date separator should be shown before this message.
pub fn should_show_date_separator(msg: &Message, prev: Option<&Message>) -> bool {
    use chrono::{Local, TimeZone, Datelike};

    let Some(prev) = prev else {
        // First message always gets a date
        return true;
    };

    // Check if days are different
    let msg_date = Local.timestamp_opt(msg.date, 0).single();
    let prev_date = Local.timestamp_opt(prev.date, 0).single();

    match (msg_date, prev_date) {
        (Some(m), Some(p)) => {
            m.year() != p.year() || m.ordinal() != p.ordinal()
        }
        _ => false,
    }
}

/// Creates a centered date separator widget.
pub fn create_date_separator(timestamp: i64) -> gtk::Box {
    use chrono::{Local, TimeZone};

    let container = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    container.set_halign(gtk::Align::Center);
    container.set_margin_top(12);
    container.set_margin_bottom(8);

    let label = if let Some(dt) = Local.timestamp_opt(timestamp, 0).single() {
        let now = Local::now();
        let today = now.date_naive();
        let msg_date = dt.date_naive();

        if msg_date == today {
            "Today".to_string()
        } else if msg_date == today.pred_opt().unwrap_or(today) {
            "Yesterday".to_string()
        } else if (today - msg_date).num_days() < 7 {
            // Day name (e.g., "Monday")
            dt.format("%A").to_string()
        } else {
            // Date format
            dt.format("%d/%m/%Y").to_string()
        }
    } else {
        "Unknown date".to_string()
    };

    let label_widget = gtk::Label::new(Some(&label));
    label_widget.add_css_class("date-separator");

    container.append(&label_widget);
    container
}
