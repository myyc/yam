mod content;
mod helpers;
mod menu;
mod photo;
mod preview;
mod sticker;
mod video;

pub use sticker::STICKER_SIZE;

use adw::prelude::*;
use adw::subclass::prelude::*;
use gtk::glib;

use crate::telegram::{Message, MessageContent};

/// Position of a message within a group of consecutive messages from the same sender.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupPosition {
    /// Single message, not grouped
    Single,
    /// First message in a group
    First,
    /// Middle message in a group
    Middle,
    /// Last message in a group
    Last,
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct MessageRow {}

    #[glib::object_subclass]
    impl ObjectSubclass for MessageRow {
        const NAME: &'static str = "MessageRow";
        type Type = super::MessageRow;
        type ParentType = gtk::Box;
    }

    impl ObjectImpl for MessageRow {}
    impl WidgetImpl for MessageRow {}
    impl BoxImpl for MessageRow {}
}

glib::wrapper! {
    pub struct MessageRow(ObjectSubclass<imp::MessageRow>)
        @extends gtk::Box, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

impl MessageRow {
    pub fn new(message: &Message, show_sender: bool, group_pos: GroupPosition, can_delete: bool) -> Self {
        let row: Self = glib::Object::builder()
            .property("orientation", gtk::Orientation::Horizontal)
            .property("spacing", 0)
            .build();
        row.setup_ui(message, show_sender, group_pos, can_delete);
        row
    }

    fn setup_ui(&self, message: &Message, show_sender: bool, group_pos: GroupPosition, can_delete: bool) {
        // Store message_id for selection mode lookup
        let msg_id = message.id;
        unsafe { self.set_data("message_id", msg_id); }
        self.add_css_class("message-row");

        // Click gesture: single click for selection mode toggle, double click for reply
        let gesture = gtk::GestureClick::new();
        gesture.connect_released(move |gesture, n_press, _, _| {
            if let Some(widget) = gesture.widget() {
                let variant = msg_id.to_variant();
                if n_press == 2 {
                    // Double click triggers reply
                    widget.activate_action("chat.reply-to-message", Some(&variant)).ok();
                } else {
                    // Single click toggles selection (only in selection mode)
                    widget.activate_action("chat.toggle-selection-if-active", Some(&variant)).ok();
                }
            }
        });
        self.add_controller(gesture);

        // Right-click gesture for context menu anywhere on row
        let right_click = gtk::GestureClick::new();
        right_click.set_button(3); // Secondary button
        let is_outgoing = message.is_outgoing;
        let message_text = message.content.preview();
        let row_ref: gtk::Box = self.clone().upcast();
        right_click.connect_released(move |_, _, x, y| {
            menu::show_message_menu(&row_ref, x, y, menu::MenuContext {
                is_outgoing,
                message_id: msg_id,
                message_text: message_text.clone(),
                can_delete,
            });
        });
        self.add_controller(right_click);

        // Row fills full width for selection checkbox alignment
        self.set_halign(gtk::Align::Fill);
        self.set_hexpand(true);

        // Tighter spacing for grouped messages
        match group_pos {
            GroupPosition::Single => {
                self.set_margin_top(4);
                self.set_margin_bottom(4);
            }
            GroupPosition::First => {
                self.set_margin_top(4);
                self.set_margin_bottom(1);
            }
            GroupPosition::Middle => {
                self.set_margin_top(1);
                self.set_margin_bottom(1);
            }
            GroupPosition::Last => {
                self.set_margin_top(1);
                self.set_margin_bottom(4);
            }
        }

        // Create inner content box that handles alignment
        let content_box = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        content_box.set_hexpand(true);

        if message.is_outgoing {
            content_box.set_halign(gtk::Align::End);
        } else {
            content_box.set_halign(gtk::Align::Start);
        }

        // Handle photos specially (no bubble, Telegram-style)
        if let MessageContent::Photo { caption, thumbnail, photo, width, height } = &message.content {
            photo::setup_photo_message(
                &content_box,
                message,
                show_sender,
                caption,
                thumbnail,
                photo,
                *width,
                *height,
                can_delete,
                content::create_meta_box,
            );
            self.append(&content_box);
            self.add_selection_checkbox(msg_id);
            return;
        }

        if let MessageContent::Sticker { emoji, thumbnail, sticker, width, height } = &message.content {
            sticker::setup_sticker_message(
                &content_box,
                message,
                show_sender,
                emoji,
                thumbnail,
                sticker,
                *width,
                *height,
                can_delete,
                content::create_meta_box,
            );
            self.append(&content_box);
            self.add_selection_checkbox(msg_id);
            return;
        }

        // Handle videos with inline playback
        if let MessageContent::Video { caption, thumbnail, video, width, height, duration } = &message.content {
            video::setup_video_message(
                &content_box,
                message,
                show_sender,
                caption,
                thumbnail,
                video,
                *width,
                *height,
                *duration,
                can_delete,
                content::create_meta_box,
            );
            self.append(&content_box);
            self.add_selection_checkbox(msg_id);
            return;
        }

        // Standard bubble for all other content
        content::setup_bubble_message(&content_box, message, show_sender, group_pos, can_delete);
        self.append(&content_box);
        self.add_selection_checkbox(msg_id);
    }

    /// Adds a selection checkbox on the right side (hidden by default, shown in selection mode).
    fn add_selection_checkbox(&self, message_id: i64) {
        let checkbox = gtk::CheckButton::new();
        checkbox.add_css_class("selection-check");
        checkbox.set_valign(gtk::Align::Center);
        checkbox.set_visible(false); // Hidden until selection mode

        // Store message_id on checkbox for lookup
        unsafe { checkbox.set_data("message_id", message_id); }
        // Flag to prevent recursion when programmatically setting value
        unsafe { checkbox.set_data("programmatic", false); }

        // Connect click to toggle selection
        checkbox.connect_toggled(move |check| {
            // Skip if this is a programmatic change
            let is_programmatic = unsafe {
                check.data::<bool>("programmatic")
                    .map(|ptr| *ptr.as_ref())
                    .unwrap_or(false)
            };
            if is_programmatic {
                return;
            }

            // Use activate_action to toggle selection
            let variant = message_id.to_variant();
            check.activate_action("chat.toggle-selection", Some(&variant)).ok();
        });

        self.append(&checkbox);
    }

    /// Sets the selection state of this row's checkbox.
    pub fn set_selected(&self, selected: bool) {
        // Find the checkbox (last child)
        let mut child = self.last_child();
        while let Some(widget) = child {
            if let Some(checkbox) = widget.downcast_ref::<gtk::CheckButton>() {
                if checkbox.has_css_class("selection-check") {
                    // Set flag to prevent toggled handler from firing action
                    unsafe { checkbox.set_data("programmatic", true); }
                    checkbox.set_active(selected);
                    unsafe { checkbox.set_data("programmatic", false); }
                    break;
                }
            }
            child = widget.prev_sibling();
        }

        // Update CSS class
        if selected {
            self.add_css_class("selected");
        } else {
            self.remove_css_class("selected");
        }
    }
}
