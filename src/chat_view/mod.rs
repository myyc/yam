mod album;
mod emoji;
mod helpers;
mod history;
mod messages;

use adw::prelude::*;
use adw::subclass::prelude::*;
use gtk::{gio, glib};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::message_row::MessageRow;
use crate::sticker_picker::StickerPicker;
use crate::telegram::{Chat, ChatKind, MediaItem, Message, MessageContent, TelegramService};
use helpers::create_attach_menu_item;

/// Cached state for a chat (scrolled window + messages).
struct ChatCache {
    scrolled_window: gtk::ScrolledWindow,
    message_list: gtk::Box,
    messages: HashMap<i64, Message>,
    oldest_message_id: i64,
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct ChatView {
        pub message_list: RefCell<Option<gtk::Box>>,
        pub scrolled_window: RefCell<Option<gtk::ScrolledWindow>>,
        pub typing_label: RefCell<Option<gtk::Label>>,
        pub reply_bar: RefCell<Option<gtk::Box>>,
        pub entry: RefCell<Option<gtk::TextView>>,
        pub send_button: RefCell<Option<gtk::Button>>,
        pub sticker_picker: RefCell<Option<Rc<StickerPicker>>>,
        pub emoji_suggest_popover: RefCell<Option<gtk::Popover>>,
        pub emoji_suggest_box: RefCell<Option<gtk::Box>>,
        pub emoji_query: RefCell<String>,
        pub service: RefCell<Option<Rc<TelegramService>>>,
        pub current_chat_id: RefCell<i64>,
        pub is_group: RefCell<bool>,
        // Message accumulation
        pub messages: RefCell<HashMap<i64, Message>>,
        // Infinite scroll state
        pub oldest_message_id: RefCell<i64>,
        pub is_loading_history: RefCell<bool>,
        // Input vs channel mode
        pub input_container: RefCell<Option<gtk::Box>>,
        pub channel_bar: RefCell<Option<gtk::Box>>,
        pub mute_button: RefCell<Option<gtk::Button>>,
        pub is_muted: RefCell<bool>,
        // Typing indicator state: user_id -> (name, timeout_source_id)
        pub typing_users: RefCell<HashMap<i64, (String, Option<glib::SourceId>)>>,
        // Last read outbox message ID (for marking sent messages as read)
        pub last_read_outbox_message_id: RefCell<i64>,
        // Attach menu items for photo sending
        pub attach_photo_button: RefCell<Option<gtk::Button>>,
        pub attach_popover: RefCell<Option<gtk::Popover>>,
        // Per-chat cache for instant switching
        pub chat_cache: RefCell<HashMap<i64, ChatCache>>,
        // Reply state
        pub reply_to_message_id: RefCell<Option<i64>>,
        pub reply_name_label: RefCell<Option<gtk::Label>>,
        pub reply_text_label: RefCell<Option<gtk::Label>>,
        // Edit state
        pub editing_message_id: RefCell<Option<i64>>,
        pub edit_bar: RefCell<Option<gtk::Box>>,
        pub edit_text_label: RefCell<Option<gtk::Label>>,
        // Forward state
        pub forward_bar: RefCell<Option<gtk::Box>>,
        pub forward_messages: RefCell<Vec<(i64, String)>>, // (message_id, preview_text)
        pub forward_from_chat_id: RefCell<i64>,
        pub forward_text_label: RefCell<Option<gtk::Label>>,
        // Selection state
        pub selection_mode: RefCell<bool>,
        pub selected_messages: RefCell<HashSet<i64>>,
        pub selection_toolbar: RefCell<Option<gtk::Box>>,
        pub selection_count_label: RefCell<Option<gtk::Label>>,
        // Current chat info for delete permissions
        pub is_saved_messages: RefCell<bool>,
        pub is_channel: RefCell<bool>,
        // Media items for navigation in MediaViewer
        pub media_items: RefCell<Vec<MediaItem>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ChatView {
        const NAME: &'static str = "ChatView";
        type Type = super::ChatView;
        type ParentType = gtk::Box;
    }

    impl ObjectImpl for ChatView {
        fn constructed(&self) {
            self.parent_constructed();
            let obj = self.obj();
            obj.setup_ui();
        }
    }

    impl WidgetImpl for ChatView {}
    impl BoxImpl for ChatView {}
}

glib::wrapper! {
    pub struct ChatView(ObjectSubclass<imp::ChatView>)
        @extends gtk::Box, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

impl ChatView {
    pub fn new() -> Self {
        glib::Object::builder()
            .property("orientation", gtk::Orientation::Vertical)
            .build()
    }

    /// Focuses the message entry box.
    pub fn focus_entry(&self) {
        if let Some(entry) = self.imp().entry.borrow().as_ref() {
            let entry = entry.clone();
            glib::idle_add_local_once(move || {
                entry.grab_focus();
            });
        }
    }

    /// Returns all media items in the current chat for MediaViewer navigation.
    pub fn get_media_items(&self) -> Vec<MediaItem> {
        self.imp().media_items.borrow().clone()
    }

    fn setup_ui(&self) {
        let imp = self.imp();

        // Note: scrolled window and message list are created per-chat in load_chat()

        // Typing indicator (hidden by default)
        let typing_label = gtk::Label::new(None);
        typing_label.set_halign(gtk::Align::Start);
        typing_label.set_margin_start(16);
        typing_label.set_margin_bottom(4);
        typing_label.add_css_class("dim-label");
        typing_label.add_css_class("caption");
        typing_label.set_visible(false);

        // Reply bar (hidden by default)
        let reply_bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        reply_bar.set_margin_start(12);
        reply_bar.set_margin_end(12);
        reply_bar.set_margin_top(8);
        reply_bar.add_css_class("reply-bar");
        reply_bar.set_visible(false);

        let reply_icon = gtk::Image::from_icon_name("mail-reply-sender-symbolic");
        reply_icon.add_css_class("dim-label");
        reply_bar.append(&reply_icon);

        let reply_content = gtk::Box::new(gtk::Orientation::Vertical, 2);
        reply_content.set_hexpand(true);

        let reply_name = gtk::Label::new(None);
        reply_name.set_halign(gtk::Align::Start);
        reply_name.add_css_class("caption");
        reply_name.add_css_class("accent");

        let reply_text = gtk::Label::new(None);
        reply_text.set_halign(gtk::Align::Start);
        reply_text.add_css_class("caption");
        reply_text.add_css_class("dim-label");
        reply_text.set_ellipsize(gtk::pango::EllipsizeMode::End);

        reply_content.append(&reply_name);
        reply_content.append(&reply_text);
        reply_bar.append(&reply_content);

        let reply_close = gtk::Button::from_icon_name("window-close-symbolic");
        reply_close.add_css_class("flat");
        reply_close.add_css_class("circular");
        let view_weak = self.downgrade();
        reply_close.connect_clicked(move |_| {
            if let Some(view) = view_weak.upgrade() {
                view.cancel_reply();
            }
        });
        reply_bar.append(&reply_close);

        *imp.reply_name_label.borrow_mut() = Some(reply_name);
        *imp.reply_text_label.borrow_mut() = Some(reply_text);

        // Edit bar (hidden by default)
        let edit_bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        edit_bar.set_margin_start(12);
        edit_bar.set_margin_end(12);
        edit_bar.set_margin_top(8);
        edit_bar.add_css_class("edit-bar");
        edit_bar.set_visible(false);

        let edit_icon = gtk::Image::from_icon_name("document-edit-symbolic");
        edit_icon.add_css_class("dim-label");
        edit_bar.append(&edit_icon);

        let edit_content = gtk::Box::new(gtk::Orientation::Vertical, 2);
        edit_content.set_hexpand(true);

        let edit_title = gtk::Label::new(Some("Editing"));
        edit_title.set_halign(gtk::Align::Start);
        edit_title.add_css_class("caption");
        edit_title.add_css_class("accent");

        let edit_text = gtk::Label::new(None);
        edit_text.set_halign(gtk::Align::Start);
        edit_text.add_css_class("caption");
        edit_text.add_css_class("dim-label");
        edit_text.set_ellipsize(gtk::pango::EllipsizeMode::End);

        edit_content.append(&edit_title);
        edit_content.append(&edit_text);
        edit_bar.append(&edit_content);

        let edit_close = gtk::Button::from_icon_name("window-close-symbolic");
        edit_close.add_css_class("flat");
        edit_close.add_css_class("circular");
        let view_weak = self.downgrade();
        edit_close.connect_clicked(move |_| {
            if let Some(view) = view_weak.upgrade() {
                view.cancel_edit();
            }
        });
        edit_bar.append(&edit_close);

        *imp.edit_bar.borrow_mut() = Some(edit_bar.clone());
        *imp.edit_text_label.borrow_mut() = Some(edit_text);

        // Forward bar (hidden by default)
        let forward_bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        forward_bar.set_margin_start(12);
        forward_bar.set_margin_end(12);
        forward_bar.set_margin_top(8);
        forward_bar.add_css_class("reply-bar"); // Reuse reply-bar styling
        forward_bar.set_visible(false);

        let forward_icon = gtk::Image::from_icon_name("mail-forward-symbolic");
        forward_icon.add_css_class("dim-label");
        forward_bar.append(&forward_icon);

        let forward_content = gtk::Box::new(gtk::Orientation::Vertical, 2);
        forward_content.set_hexpand(true);

        let forward_title = gtk::Label::new(Some("Forwarding"));
        forward_title.set_halign(gtk::Align::Start);
        forward_title.add_css_class("caption");
        forward_title.add_css_class("accent");

        let forward_text = gtk::Label::new(None);
        forward_text.set_halign(gtk::Align::Start);
        forward_text.add_css_class("caption");
        forward_text.add_css_class("dim-label");
        forward_text.set_ellipsize(gtk::pango::EllipsizeMode::End);

        forward_content.append(&forward_title);
        forward_content.append(&forward_text);
        forward_bar.append(&forward_content);

        let forward_close = gtk::Button::from_icon_name("window-close-symbolic");
        forward_close.add_css_class("flat");
        forward_close.add_css_class("circular");
        let view_weak = self.downgrade();
        forward_close.connect_clicked(move |_| {
            if let Some(view) = view_weak.upgrade() {
                view.cancel_forward();
            }
        });
        forward_bar.append(&forward_close);

        *imp.forward_bar.borrow_mut() = Some(forward_bar.clone());
        *imp.forward_text_label.borrow_mut() = Some(forward_text);

        // Input area
        let input_container = gtk::Box::new(gtk::Orientation::Vertical, 0);

        let input_box = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        input_box.set_margin_start(12);
        input_box.set_margin_end(12);
        input_box.set_margin_top(8);
        input_box.set_margin_bottom(12);

        // Attachment button with menu
        let attach_button = gtk::MenuButton::new();
        attach_button.set_icon_name("mail-attachment-symbolic");
        attach_button.add_css_class("flat");
        attach_button.add_css_class("circular");
        attach_button.set_tooltip_text(Some("Attach file"));
        attach_button.set_valign(gtk::Align::End);

        let attach_popover = gtk::Popover::new();
        let attach_menu = gtk::Box::new(gtk::Orientation::Vertical, 0);
        attach_menu.set_margin_top(6);
        attach_menu.set_margin_bottom(6);

        // Photo or Video button - handler connected in set_service
        let photo_item = create_attach_menu_item("Photo or Video", "image-x-generic-symbolic");
        attach_menu.append(&photo_item);
        *imp.attach_photo_button.borrow_mut() = Some(photo_item);

        // Other menu items (not yet implemented)
        for (label, icon) in [
            ("File", "folder-documents-symbolic"),
            ("Location", "mark-location-symbolic"),
            ("Contact", "contact-new-symbolic"),
            ("Poll", "emblem-question-symbolic"),
        ] {
            let item = create_attach_menu_item(label, icon);
            let popover_clone = attach_popover.clone();
            item.connect_clicked(move |_| {
                popover_clone.popdown();
            });
            attach_menu.append(&item);
        }
        attach_popover.set_child(Some(&attach_menu));
        attach_button.set_popover(Some(&attach_popover));
        *imp.attach_popover.borrow_mut() = Some(attach_popover);

        // Text input (multi-line with wrapping)
        let entry = gtk::TextView::new();
        entry.set_wrap_mode(gtk::WrapMode::WordChar);
        entry.set_hexpand(true);
        entry.set_accepts_tab(false);
        entry.add_css_class("message-entry");
        entry.set_top_margin(8);
        entry.set_bottom_margin(8);
        entry.set_left_margin(12);
        entry.set_right_margin(12);

        // Simple frame for styling
        let entry_frame = gtk::Frame::new(None);
        entry_frame.set_child(Some(&entry));
        entry_frame.set_hexpand(true);
        entry_frame.add_css_class("message-entry-frame");

        // Emoji button with GNOME EmojiChooser
        let emoji_button = gtk::MenuButton::new();
        emoji_button.set_icon_name("face-smile-symbolic");
        emoji_button.add_css_class("flat");
        emoji_button.add_css_class("circular");
        emoji_button.set_tooltip_text(Some("Emoji"));
        emoji_button.set_valign(gtk::Align::End);

        let emoji_chooser = gtk::EmojiChooser::new();
        let entry_clone = entry.clone();
        emoji_chooser.connect_emoji_picked(move |_, emoji| {
            let buffer = entry_clone.buffer();
            buffer.insert_at_cursor(emoji);
        });
        emoji_button.set_popover(Some(&emoji_chooser));

        // Sticker button with picker
        let sticker_button = gtk::MenuButton::new();
        sticker_button.set_icon_name("sticker-symbolic");
        sticker_button.add_css_class("flat");
        sticker_button.add_css_class("circular");
        sticker_button.set_tooltip_text(Some("Stickers"));
        sticker_button.set_valign(gtk::Align::End);

        let sticker_picker = StickerPicker::new();
        sticker_button.set_popover(Some(sticker_picker.popover()));

        // Load stickers when popover opens
        let picker_clone = Rc::clone(&sticker_picker);
        sticker_picker.popover().connect_show(move |_| {
            picker_clone.load_stickers();
        });

        *imp.sticker_picker.borrow_mut() = Some(sticker_picker);

        // Send button
        let send_button = gtk::Button::from_icon_name("mail-send-symbolic");
        send_button.add_css_class("suggested-action");
        send_button.add_css_class("circular");
        send_button.set_valign(gtk::Align::End);

        input_box.append(&attach_button);
        input_box.append(&entry_frame);
        input_box.append(&emoji_button);
        input_box.append(&sticker_button);
        input_box.append(&send_button.clone());

        // Emoji suggestion popover (for :text autocomplete)
        let emoji_suggest_popover = gtk::Popover::new();
        emoji_suggest_popover.set_autohide(false);
        emoji_suggest_popover.set_has_arrow(false);
        emoji_suggest_popover.set_position(gtk::PositionType::Top);
        emoji_suggest_popover.set_parent(&entry_frame);

        let emoji_suggest_box = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        emoji_suggest_box.set_margin_start(8);
        emoji_suggest_box.set_margin_end(8);
        emoji_suggest_box.set_margin_top(4);
        emoji_suggest_box.set_margin_bottom(4);
        emoji_suggest_popover.set_child(Some(&emoji_suggest_box));

        *imp.emoji_suggest_popover.borrow_mut() = Some(emoji_suggest_popover);
        *imp.emoji_suggest_box.borrow_mut() = Some(emoji_suggest_box);

        *imp.entry.borrow_mut() = Some(entry);
        *imp.send_button.borrow_mut() = Some(send_button);

        input_container.append(&reply_bar);
        input_container.append(&edit_bar);
        input_container.append(&forward_bar);
        input_container.append(&input_box);

        // Channel bar (for channels where user can't send messages)
        let channel_bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        channel_bar.set_margin_start(12);
        channel_bar.set_margin_end(12);
        channel_bar.set_margin_top(8);
        channel_bar.set_margin_bottom(12);
        channel_bar.set_halign(gtk::Align::Center);
        channel_bar.set_visible(false);

        let mute_button = gtk::Button::new();
        mute_button.set_icon_name("audio-volume-high-symbolic");
        mute_button.set_label("Mute");
        mute_button.add_css_class("pill");

        let view_weak = self.downgrade();
        mute_button.connect_clicked(move |btn| {
            if let Some(view) = view_weak.upgrade() {
                let imp = view.imp();
                let chat_id = *imp.current_chat_id.borrow();
                let is_muted = *imp.is_muted.borrow();

                if chat_id != 0 {
                    if let Some(service) = imp.service.borrow().as_ref() {
                        // Toggle mute state
                        service.set_chat_muted(chat_id, !is_muted);
                        *imp.is_muted.borrow_mut() = !is_muted;

                        // Update button appearance
                        if !is_muted {
                            btn.set_icon_name("audio-volume-muted-symbolic");
                            btn.set_label("Unmute");
                        } else {
                            btn.set_icon_name("audio-volume-high-symbolic");
                            btn.set_label("Mute");
                        }
                    }
                }
            }
        });

        channel_bar.append(&mute_button);

        // Note: scrolled window is added in load_chat(), before these elements
        self.append(&typing_label);
        self.append(&input_container);
        self.append(&channel_bar);

        *imp.typing_label.borrow_mut() = Some(typing_label);
        *imp.reply_bar.borrow_mut() = Some(reply_bar);
        *imp.input_container.borrow_mut() = Some(input_container);
        *imp.channel_bar.borrow_mut() = Some(channel_bar);
        *imp.mute_button.borrow_mut() = Some(mute_button);

        // Set up actions for clickable elements
        self.setup_actions();
    }

    /// Sets up the action group for chat-related actions.
    fn setup_actions(&self) {
        let action_group = gio::SimpleActionGroup::new();

        // Action to scroll to a specific message
        let scroll_action = gio::SimpleAction::new("scroll-to-message", Some(glib::VariantTy::INT64));
        let view_weak = self.downgrade();
        scroll_action.connect_activate(move |_, param| {
            if let Some(view) = view_weak.upgrade() {
                if let Some(message_id) = param.and_then(|p| p.get::<i64>()) {
                    view.scroll_to_message(message_id);
                }
            }
        });
        action_group.add_action(&scroll_action);

        // Action to show user info
        let user_info_action = gio::SimpleAction::new("show-user-info", Some(glib::VariantTy::INT64));
        let view_weak = self.downgrade();
        user_info_action.connect_activate(move |_, param| {
            if let Some(view) = view_weak.upgrade() {
                if let Some(user_id) = param.and_then(|p| p.get::<i64>()) {
                    view.show_user_info(user_id);
                }
            }
        });
        action_group.add_action(&user_info_action);

        // Action to start reply to a message
        let reply_action = gio::SimpleAction::new("reply-to-message", Some(glib::VariantTy::INT64));
        let view_weak = self.downgrade();
        reply_action.connect_activate(move |_, param| {
            if let Some(view) = view_weak.upgrade() {
                if let Some(message_id) = param.and_then(|p| p.get::<i64>()) {
                    view.start_reply(message_id);
                }
            }
        });
        action_group.add_action(&reply_action);

        // Action to copy text
        let copy_action = gio::SimpleAction::new("copy-text", Some(glib::VariantTy::STRING));
        copy_action.connect_activate(move |_, param| {
            if let Some(text) = param.and_then(|p| p.get::<String>()) {
                if let Some(display) = gtk::gdk::Display::default() {
                    display.clipboard().set_text(&text);
                }
            }
        });
        action_group.add_action(&copy_action);

        // Action to select a message (enters selection mode)
        let select_action = gio::SimpleAction::new("select", Some(glib::VariantTy::INT64));
        let view_weak = self.downgrade();
        select_action.connect_activate(move |_, param| {
            if let Some(view) = view_weak.upgrade() {
                if let Some(message_id) = param.and_then(|p| p.get::<i64>()) {
                    view.enter_selection_mode();
                    view.toggle_message_selection(message_id);
                }
            }
        });
        action_group.add_action(&select_action);

        // Action to forward a single message
        let forward_action = gio::SimpleAction::new("forward", Some(glib::VariantTy::INT64));
        let view_weak = self.downgrade();
        forward_action.connect_activate(move |_, param| {
            if let Some(view) = view_weak.upgrade() {
                if let Some(message_id) = param.and_then(|p| p.get::<i64>()) {
                    view.show_forward_dialog_for_messages(vec![message_id]);
                }
            }
        });
        action_group.add_action(&forward_action);

        // Action to delete a single message (shows confirmation dialog)
        let delete_action = gio::SimpleAction::new("delete", Some(glib::VariantTy::INT64));
        let view_weak = self.downgrade();
        delete_action.connect_activate(move |_, param| {
            if let Some(view) = view_weak.upgrade() {
                if let Some(message_id) = param.and_then(|p| p.get::<i64>()) {
                    view.show_delete_dialog(vec![message_id]);
                }
            }
        });
        action_group.add_action(&delete_action);

        // Action to edit a message
        let edit_action = gio::SimpleAction::new("edit", Some(glib::VariantTy::INT64));
        let view_weak = self.downgrade();
        edit_action.connect_activate(move |_, param| {
            if let Some(view) = view_weak.upgrade() {
                if let Some(message_id) = param.and_then(|p| p.get::<i64>()) {
                    view.start_edit(message_id);
                }
            }
        });
        action_group.add_action(&edit_action);

        // Action to exit selection mode
        let exit_sel_action = gio::SimpleAction::new("exit-selection", None);
        let view_weak = self.downgrade();
        exit_sel_action.connect_activate(move |_, _| {
            if let Some(view) = view_weak.upgrade() {
                view.exit_selection_mode();
            }
        });
        action_group.add_action(&exit_sel_action);

        // Action to forward selected messages
        let forward_sel_action = gio::SimpleAction::new("forward-selected", None);
        let view_weak = self.downgrade();
        forward_sel_action.connect_activate(move |_, _| {
            if let Some(view) = view_weak.upgrade() {
                let selected: Vec<i64> = view.imp().selected_messages.borrow().iter().copied().collect();
                if !selected.is_empty() {
                    view.show_forward_dialog_for_messages(selected);
                }
            }
        });
        action_group.add_action(&forward_sel_action);

        // Action to toggle selection for a message (always toggles)
        let toggle_sel_action = gio::SimpleAction::new("toggle-selection", Some(glib::VariantTy::INT64));
        let view_weak = self.downgrade();
        toggle_sel_action.connect_activate(move |_, param| {
            if let Some(view) = view_weak.upgrade() {
                if let Some(msg_id) = param.and_then(|p| p.get::<i64>()) {
                    view.toggle_message_selection(msg_id);
                }
            }
        });
        action_group.add_action(&toggle_sel_action);

        // Action to toggle selection only if in selection mode (for clicking messages)
        let toggle_if_active_action = gio::SimpleAction::new("toggle-selection-if-active", Some(glib::VariantTy::INT64));
        let view_weak = self.downgrade();
        toggle_if_active_action.connect_activate(move |_, param| {
            if let Some(view) = view_weak.upgrade() {
                let is_selection_mode = *view.imp().selection_mode.borrow();
                if is_selection_mode {
                    if let Some(msg_id) = param.and_then(|p| p.get::<i64>()) {
                        view.toggle_message_selection(msg_id);
                    }
                }
            }
        });
        action_group.add_action(&toggle_if_active_action);

        // Action to delete selected messages (shows confirmation dialog)
        let delete_sel_action = gio::SimpleAction::new("delete-selected", None);
        let view_weak = self.downgrade();
        delete_sel_action.connect_activate(move |_, _| {
            if let Some(view) = view_weak.upgrade() {
                let selected: Vec<i64> = view.imp().selected_messages.borrow().iter().copied().collect();
                if !selected.is_empty() {
                    view.show_delete_dialog(selected);
                }
            }
        });
        action_group.add_action(&delete_sel_action);

        self.insert_action_group("chat", Some(&action_group));
    }

    /// Starts replying to a message.
    pub fn start_reply(&self, message_id: i64) {
        let imp = self.imp();

        // Look up the message to get sender name and preview
        let msg = imp.messages.borrow().get(&message_id).cloned();
        if let Some(msg) = msg {
            *imp.reply_to_message_id.borrow_mut() = Some(message_id);

            // Update labels
            if let Some(label) = imp.reply_name_label.borrow().as_ref() {
                label.set_text(&format!("Replying to {}", msg.sender_name));
            }
            if let Some(label) = imp.reply_text_label.borrow().as_ref() {
                label.set_text(&msg.content.preview());
            }

            // Show reply bar
            if let Some(reply_bar) = imp.reply_bar.borrow().as_ref() {
                reply_bar.set_visible(true);
            }

            // Focus entry
            self.focus_entry();
        }
    }

    /// Cancels the current reply.
    pub fn cancel_reply(&self) {
        let imp = self.imp();
        *imp.reply_to_message_id.borrow_mut() = None;

        if let Some(reply_bar) = imp.reply_bar.borrow().as_ref() {
            reply_bar.set_visible(false);
        }
    }

    /// Starts editing a message.
    pub fn start_edit(&self, message_id: i64) {
        let imp = self.imp();

        // Look up the message to get its text content
        let msg = imp.messages.borrow().get(&message_id).cloned();
        if let Some(msg) = msg {
            // Only text messages can be edited
            let text = match &msg.content {
                crate::telegram::MessageContent::Text { text } => text.text.clone(),
                _ => return, // Can't edit non-text messages
            };

            // Cancel any active reply
            self.cancel_reply();

            *imp.editing_message_id.borrow_mut() = Some(message_id);

            // Update edit bar preview
            if let Some(label) = imp.edit_text_label.borrow().as_ref() {
                label.set_text(&text);
            }

            // Show edit bar
            if let Some(edit_bar) = imp.edit_bar.borrow().as_ref() {
                edit_bar.set_visible(true);
            }

            // Set the entry text to the message content
            if let Some(entry) = imp.entry.borrow().as_ref() {
                entry.buffer().set_text(&text);
                // Move cursor to end
                let buffer = entry.buffer();
                let end = buffer.end_iter();
                buffer.place_cursor(&end);
            }

            // Focus entry
            self.focus_entry();
        }
    }

    /// Cancels the current edit.
    pub fn cancel_edit(&self) {
        let imp = self.imp();
        *imp.editing_message_id.borrow_mut() = None;

        if let Some(edit_bar) = imp.edit_bar.borrow().as_ref() {
            edit_bar.set_visible(false);
        }

        // Clear the entry
        if let Some(entry) = imp.entry.borrow().as_ref() {
            entry.buffer().set_text("");
        }
    }

    /// Starts forwarding messages to this chat.
    pub fn start_forward(&self, from_chat_id: i64, messages: Vec<(i64, String)>) {
        let imp = self.imp();

        // Cancel any active reply/edit
        self.cancel_reply();
        self.cancel_edit();

        *imp.forward_from_chat_id.borrow_mut() = from_chat_id;
        *imp.forward_messages.borrow_mut() = messages.clone();

        // Update forward bar text
        if let Some(label) = imp.forward_text_label.borrow().as_ref() {
            if messages.len() == 1 {
                label.set_text(&messages[0].1);
            } else {
                label.set_text(&format!("{} messages", messages.len()));
            }
        }

        // Show forward bar
        if let Some(forward_bar) = imp.forward_bar.borrow().as_ref() {
            forward_bar.set_visible(true);
        }

        // Focus entry
        self.focus_entry();
    }

    /// Cancels the current forward.
    pub fn cancel_forward(&self) {
        let imp = self.imp();
        imp.forward_messages.borrow_mut().clear();
        *imp.forward_from_chat_id.borrow_mut() = 0;

        if let Some(forward_bar) = imp.forward_bar.borrow().as_ref() {
            forward_bar.set_visible(false);
        }
    }

    /// Finds the last editable (outgoing text) message in the current chat.
    pub fn find_last_editable_message(&self) -> Option<i64> {
        let imp = self.imp();
        let messages = imp.messages.borrow();

        // Get all outgoing text messages, sorted by date descending
        let mut outgoing_text: Vec<_> = messages
            .values()
            .filter(|m| m.is_outgoing && matches!(m.content, crate::telegram::MessageContent::Text { .. }))
            .collect();

        outgoing_text.sort_by(|a, b| b.date.cmp(&a.date).then(b.id.cmp(&a.id)));

        outgoing_text.first().map(|m| m.id)
    }

    /// Enters selection mode and shows the selection toolbar.
    pub fn enter_selection_mode(&self) {
        let imp = self.imp();
        if *imp.selection_mode.borrow() {
            return; // Already in selection mode
        }
        *imp.selection_mode.borrow_mut() = true;

        // Add selection-mode class to message list for CSS
        if let Some(message_list) = imp.message_list.borrow().as_ref() {
            message_list.add_css_class("selection-mode");
            // Show all selection checkboxes
            self.set_checkboxes_visible(message_list, true);
        }

        // Create and show the selection toolbar
        self.show_selection_toolbar();
    }

    /// Exits selection mode and hides the selection toolbar.
    pub fn exit_selection_mode(&self) {
        let imp = self.imp();
        *imp.selection_mode.borrow_mut() = false;
        imp.selected_messages.borrow_mut().clear();

        // Remove selection-mode class from message list
        if let Some(message_list) = imp.message_list.borrow().as_ref() {
            message_list.remove_css_class("selection-mode");
            // Hide all selection checkboxes
            self.set_checkboxes_visible(message_list, false);
        }

        // Hide and remove the selection toolbar
        self.hide_selection_toolbar();

        // Remove selection styling from all messages
        self.update_all_message_selection_ui();
    }

    /// Shows or hides all selection checkboxes in message rows.
    fn set_checkboxes_visible(&self, message_list: &gtk::Box, visible: bool) {
        let mut child = message_list.first_child();
        while let Some(widget) = child {
            if let Some(row) = widget.downcast_ref::<MessageRow>() {
                // Find the checkbox (last child with selection-check class)
                let mut row_child = row.last_child();
                while let Some(rc) = row_child {
                    if rc.has_css_class("selection-check") {
                        rc.set_visible(visible);
                        if visible {
                            rc.set_margin_start(16);
                        }
                        break;
                    }
                    row_child = rc.prev_sibling();
                }
            }
            child = widget.next_sibling();
        }
    }

    /// Toggles the selection state of a message.
    pub fn toggle_message_selection(&self, message_id: i64) {
        let imp = self.imp();
        let mut selected = imp.selected_messages.borrow_mut();
        if selected.contains(&message_id) {
            selected.remove(&message_id);
        } else {
            selected.insert(message_id);
        }
        let count = selected.len();
        drop(selected);

        // Exit selection mode if no messages selected
        if count == 0 {
            self.exit_selection_mode();
            return;
        }

        self.update_selection_count(count);
        self.update_message_row_selection(message_id);
    }

    /// Shows the selection toolbar at the bottom.
    fn show_selection_toolbar(&self) {
        let imp = self.imp();

        // Hide input container
        if let Some(input_container) = imp.input_container.borrow().as_ref() {
            input_container.set_visible(false);
        }
        if let Some(channel_bar) = imp.channel_bar.borrow().as_ref() {
            channel_bar.set_visible(false);
        }

        // Create toolbar if it doesn't exist
        if imp.selection_toolbar.borrow().is_none() {
            let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            toolbar.add_css_class("selection-toolbar");
            toolbar.set_margin_start(12);
            toolbar.set_margin_end(12);
            toolbar.set_margin_top(8);
            toolbar.set_margin_bottom(12);

            // Cancel button
            let cancel_btn = gtk::Button::with_label("Cancel");
            cancel_btn.add_css_class("flat");
            cancel_btn.connect_clicked(|btn| {
                btn.activate_action("chat.exit-selection", None).ok();
            });
            toolbar.append(&cancel_btn);

            // Selection count label
            let count_label = gtk::Label::new(Some("0 selected"));
            count_label.set_hexpand(true);
            count_label.add_css_class("dim-label");
            toolbar.append(&count_label);
            *imp.selection_count_label.borrow_mut() = Some(count_label);

            // Forward button
            let forward_btn = gtk::Button::from_icon_name("mail-forward-symbolic");
            forward_btn.set_tooltip_text(Some("Forward selected"));
            forward_btn.add_css_class("flat");
            forward_btn.connect_clicked(|btn| {
                btn.activate_action("chat.forward-selected", None).ok();
            });
            toolbar.append(&forward_btn);

            // Delete button
            let delete_btn = gtk::Button::from_icon_name("user-trash-symbolic");
            delete_btn.add_css_class("flat");
            delete_btn.add_css_class("error");
            delete_btn.set_tooltip_text(Some("Delete selected"));
            delete_btn.connect_clicked(|btn| {
                btn.activate_action("chat.delete-selected", None).ok();
            });
            toolbar.append(&delete_btn);

            self.append(&toolbar);
            *imp.selection_toolbar.borrow_mut() = Some(toolbar);
        } else if let Some(toolbar) = imp.selection_toolbar.borrow().as_ref() {
            toolbar.set_visible(true);
        }
    }

    /// Hides the selection toolbar.
    fn hide_selection_toolbar(&self) {
        let imp = self.imp();

        if let Some(toolbar) = imp.selection_toolbar.borrow_mut().take() {
            self.remove(&toolbar);
        }
        *imp.selection_count_label.borrow_mut() = None;

        // Restore input container based on chat permissions
        if let Some(input_container) = imp.input_container.borrow().as_ref() {
            // Check if we have a service to determine permissions
            let current_chat_id = *imp.current_chat_id.borrow();
            if current_chat_id != 0 {
                // Default to showing input, will be adjusted in load_chat
                input_container.set_visible(true);
            }
        }
    }

    /// Updates the selection count label.
    fn update_selection_count(&self, count: usize) {
        let imp = self.imp();
        if let Some(label) = imp.selection_count_label.borrow().as_ref() {
            let text = if count == 1 {
                "1 selected".to_string()
            } else {
                format!("{} selected", count)
            };
            label.set_text(&text);
        }
    }

    /// Updates the selection styling for a specific message row.
    fn update_message_row_selection(&self, message_id: i64) {
        let imp = self.imp();
        let is_selected = imp.selected_messages.borrow().contains(&message_id);

        if let Some(message_list) = imp.message_list.borrow().as_ref() {
            let mut child = message_list.first_child();
            while let Some(widget) = child {
                let row_id = unsafe { widget.data::<i64>("message_id") };
                if let Some(ptr) = row_id {
                    let id = unsafe { *ptr.as_ref() };
                    if id == message_id {
                        // Use MessageRow's set_selected method
                        if let Some(row) = widget.downcast_ref::<crate::message_row::MessageRow>() {
                            row.set_selected(is_selected);
                        }
                        break;
                    }
                }
                child = widget.next_sibling();
            }
        }
    }

    /// Updates selection styling for all message rows.
    fn update_all_message_selection_ui(&self) {
        let imp = self.imp();

        if let Some(message_list) = imp.message_list.borrow().as_ref() {
            let mut child = message_list.first_child();
            while let Some(widget) = child {
                widget.remove_css_class("selected");
                child = widget.next_sibling();
            }
        }
    }

    /// Opens the forward dialog to select a target chat for forwarding.
    pub fn show_forward_dialog_for_messages(&self, message_ids: Vec<i64>) {
        let imp = self.imp();
        let from_chat_id = *imp.current_chat_id.borrow();

        // Get message previews for the forward bar
        let messages: Vec<(i64, String)> = message_ids.iter()
            .filter_map(|id| {
                imp.messages.borrow().get(id).map(|m| (*id, m.content.preview()))
            })
            .collect();

        if let Some(service) = imp.service.borrow().as_ref() {
            let view_weak = self.downgrade();
            crate::forward_dialog::show_forward_dialog(
                self,
                from_chat_id,
                messages,
                service,
                move |forward_data| {
                    if let Some(view) = view_weak.upgrade() {
                        view.exit_selection_mode();
                        // Activate window action to navigate and start forward
                        let variant = (
                            forward_data.from_chat_id,
                            forward_data.target_chat_id,
                            forward_data.messages.iter()
                                .map(|(id, preview)| (*id, preview.clone()))
                                .collect::<Vec<_>>(),
                        ).to_variant();
                        view.activate_action("win.navigate-and-forward", Some(&variant)).ok();
                    }
                },
            );
        }
    }

    /// Shows the delete confirmation dialog.
    pub fn show_delete_dialog(&self, message_ids: Vec<i64>) {
        let imp = self.imp();
        let chat_id = *imp.current_chat_id.borrow();
        let is_saved_messages = *imp.is_saved_messages.borrow();
        let is_channel = *imp.is_channel.borrow();

        // Check if any message is outgoing (for determining can_delete_for_everyone)
        let has_outgoing = message_ids.iter().any(|id| {
            imp.messages.borrow().get(id).map(|m| m.is_outgoing).unwrap_or(false)
        });

        // Determine if we can delete for everyone:
        // - In private chats: can always delete for both (within time limit, but we don't check that)
        // - In groups: can delete own messages for everyone
        // - In channels: always deletes for everyone if we can delete
        // - In saved messages: just deletes for self
        let is_private = !*imp.is_group.borrow() && !is_channel;
        let can_delete_for_everyone = !is_saved_messages && (is_private || has_outgoing || is_channel);

        if let Some(service) = imp.service.borrow().as_ref() {
            let view_weak = self.downgrade();
            crate::delete_dialog::show_delete_dialog(
                self,
                crate::delete_dialog::DeleteContext {
                    chat_id,
                    message_ids,
                    is_saved_messages,
                    is_private_chat: is_private,
                    is_outgoing: has_outgoing,
                    can_delete_for_everyone,
                },
                service,
                move || {
                    if let Some(view) = view_weak.upgrade() {
                        view.exit_selection_mode();
                    }
                },
            );
        }
    }

    /// Sets the Telegram service for this chat view.
    pub fn set_service(&self, service: Rc<TelegramService>) {
        let imp = self.imp();
        *imp.service.borrow_mut() = Some(Rc::clone(&service));

        // Connect message history callback
        let view_weak = self.downgrade();
        service.connect_message_history(Box::new(move |chat_id, messages| {
            if let Some(view) = view_weak.upgrade() {
                if *view.imp().current_chat_id.borrow() == chat_id {
                    view.add_messages(messages);
                }
            }
        }));

        // Connect new message callback
        let view_weak = self.downgrade();
        service.connect_new_message(Box::new(move |message| {
            if let Some(view) = view_weak.upgrade() {
                let current_chat = *view.imp().current_chat_id.borrow();
                if current_chat == message.chat_id {
                    // Current chat - add and render
                    view.add_messages(vec![message]);
                } else {
                    // Other chat - add to cache if it exists
                    let mut cache = view.imp().chat_cache.borrow_mut();
                    if let Some(entry) = cache.get_mut(&message.chat_id) {
                        entry.messages.insert(message.id, message);
                    }
                }
            }
        }));

        // Connect read outbox callback (for read receipts)
        let view_weak = self.downgrade();
        service.connect_read_outbox(Box::new(move |chat_id, last_read_id| {
            if let Some(view) = view_weak.upgrade() {
                if *view.imp().current_chat_id.borrow() == chat_id {
                    view.mark_messages_read(last_read_id);
                }
            }
        }));

        // Connect file update callback (for when downloads complete)
        let view_weak = self.downgrade();
        service.connect_file_update(Box::new(move |file_id, local_path| {
            if let Some(path) = local_path {
                if let Some(view) = view_weak.upgrade() {
                    view.update_file_in_messages(file_id, &path);
                    view.render_messages();
                }
            }
        }));

        // Connect messages deleted callback (for when messages are deleted)
        let view_weak = self.downgrade();
        service.connect_messages_deleted(Box::new(move |chat_id, message_ids| {
            if let Some(view) = view_weak.upgrade() {
                view.handle_messages_deleted(chat_id, message_ids);
            }
        }));

        // Connect message content update callback (for when messages are edited)
        let view_weak = self.downgrade();
        service.connect_message_content(Box::new(move |chat_id, message_id, new_content| {
            if let Some(view) = view_weak.upgrade() {
                view.handle_message_content_update(chat_id, message_id, new_content);
            }
        }));

        // Connect send functionality
        let entry = imp.entry.borrow().as_ref().cloned();
        let send_button = imp.send_button.borrow().as_ref().cloned();

        if let (Some(entry), Some(send_button)) = (entry, send_button) {
            // Enter key sends (Shift+Enter for newline)
            let key_controller = gtk::EventControllerKey::new();
            let view_weak = self.downgrade();
            let service_clone = Rc::clone(&service);
            let entry_clone = entry.clone();
            key_controller.connect_key_pressed(move |_, key, _, modifier| {
                if key == gtk::gdk::Key::Return && !modifier.contains(gtk::gdk::ModifierType::SHIFT_MASK) {
                    if let Some(view) = view_weak.upgrade() {
                        let buffer = entry_clone.buffer();
                        let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false).to_string();
                        let chat_id = *view.imp().current_chat_id.borrow();

                        // Check if we're in edit mode
                        let edit_id = *view.imp().editing_message_id.borrow();
                        if let Some(msg_id) = edit_id {
                            if !text.is_empty() && chat_id != 0 {
                                service_clone.edit_message_text(chat_id, msg_id, &text);
                                buffer.set_text("");
                                view.cancel_edit();
                            }
                            return glib::Propagation::Stop;
                        }

                        // Check if we're in forward mode
                        let forward_msgs: Vec<i64> = view.imp().forward_messages.borrow()
                            .iter().map(|(id, _)| *id).collect();
                        let forward_from = *view.imp().forward_from_chat_id.borrow();
                        if !forward_msgs.is_empty() && forward_from != 0 && chat_id != 0 {
                            // Send optional text first
                            if !text.is_empty() {
                                service_clone.send_message(chat_id, &text, None);
                            }
                            // Forward messages (must be sorted)
                            let mut sorted_ids = forward_msgs;
                            sorted_ids.sort();
                            service_clone.forward_messages(forward_from, chat_id, &sorted_ids);
                            buffer.set_text("");
                            view.cancel_forward();
                            return glib::Propagation::Stop;
                        }

                        // Normal send with optional reply
                        if !text.is_empty() && chat_id != 0 {
                            let reply_to = *view.imp().reply_to_message_id.borrow();
                            service_clone.send_message(chat_id, &text, reply_to);
                            buffer.set_text("");
                            view.cancel_reply();
                        }
                    }
                    return glib::Propagation::Stop;
                }
                // Up arrow with empty text edits last outgoing message
                if key == gtk::gdk::Key::Up {
                    if let Some(view) = view_weak.upgrade() {
                        let buffer = entry_clone.buffer();
                        let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false).to_string();
                        // Only trigger if text is empty and not already editing
                        // Check and drop borrow before calling start_edit
                        let is_editing = view.imp().editing_message_id.borrow().is_some();
                        if text.is_empty() && !is_editing {
                            if let Some(msg_id) = view.find_last_editable_message() {
                                view.start_edit(msg_id);
                                return glib::Propagation::Stop;
                            }
                        }
                    }
                }
                // Escape cancels edit/forward/reply mode
                if key == gtk::gdk::Key::Escape {
                    if let Some(view) = view_weak.upgrade() {
                        // Check and drop borrow before calling cancel methods
                        let is_editing = view.imp().editing_message_id.borrow().is_some();
                        if is_editing {
                            view.cancel_edit();
                            return glib::Propagation::Stop;
                        }
                        let is_forwarding = !view.imp().forward_messages.borrow().is_empty();
                        if is_forwarding {
                            view.cancel_forward();
                            return glib::Propagation::Stop;
                        }
                        let is_replying = view.imp().reply_to_message_id.borrow().is_some();
                        if is_replying {
                            view.cancel_reply();
                            return glib::Propagation::Stop;
                        }
                    }
                }
                glib::Propagation::Proceed
            });
            entry.add_controller(key_controller);

            // Send button click
            let view_weak = self.downgrade();
            let service_clone = Rc::clone(&service);
            let entry_clone = entry.clone();
            send_button.connect_clicked(move |_| {
                if let Some(view) = view_weak.upgrade() {
                    let buffer = entry_clone.buffer();
                    let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false).to_string();
                    let chat_id = *view.imp().current_chat_id.borrow();

                    // Check if we're in edit mode
                    let edit_id = *view.imp().editing_message_id.borrow();
                    if let Some(msg_id) = edit_id {
                        if !text.is_empty() && chat_id != 0 {
                            service_clone.edit_message_text(chat_id, msg_id, &text);
                            buffer.set_text("");
                            view.cancel_edit();
                        }
                        return;
                    }

                    // Check if we're in forward mode
                    let forward_msgs: Vec<i64> = view.imp().forward_messages.borrow()
                        .iter().map(|(id, _)| *id).collect();
                    let forward_from = *view.imp().forward_from_chat_id.borrow();
                    if !forward_msgs.is_empty() && forward_from != 0 && chat_id != 0 {
                        // Send optional text first
                        if !text.is_empty() {
                            service_clone.send_message(chat_id, &text, None);
                        }
                        // Forward messages (must be sorted)
                        let mut sorted_ids = forward_msgs;
                        sorted_ids.sort();
                        service_clone.forward_messages(forward_from, chat_id, &sorted_ids);
                        buffer.set_text("");
                        view.cancel_forward();
                        return;
                    }

                    // Normal send with optional reply
                    if !text.is_empty() && chat_id != 0 {
                        let reply_to = *view.imp().reply_to_message_id.borrow();
                        service_clone.send_message(chat_id, &text, reply_to);
                        buffer.set_text("");
                        view.cancel_reply();
                    }
                }
            });
        }

        // Set up sticker picker
        if let Some(sticker_picker) = imp.sticker_picker.borrow().as_ref() {
            sticker_picker.set_service(Rc::clone(&service));

            let view_weak = self.downgrade();
            let service_clone = Rc::clone(&service);
            sticker_picker.connect_sticker_selected(Box::new(move |sticker_id| {
                if let Some(view) = view_weak.upgrade() {
                    let chat_id = *view.imp().current_chat_id.borrow();
                    if chat_id != 0 {
                        service_clone.send_sticker(chat_id, sticker_id, None);
                    }
                }
            }));
        }

        // Connect emoji search results callback
        let view_weak = self.downgrade();
        service.connect_emojis(Box::new(move |emojis| {
            if let Some(view) = view_weak.upgrade() {
                view.show_emoji_suggestions(&emojis);
            }
        }));

        // Connect chat action callback for typing indicators
        let view_weak = self.downgrade();
        let service_clone = Rc::clone(&service);
        service.connect_chat_action(Box::new(move |chat_id, user_id, action| {
            if let Some(view) = view_weak.upgrade() {
                if *view.imp().current_chat_id.borrow() == chat_id {
                    view.handle_chat_action(user_id, action, &service_clone);
                }
            }
        }));

        // Connect buffer changed signal for :emoji detection
        if let Some(entry) = imp.entry.borrow().as_ref() {
            let view_weak = self.downgrade();
            let service_clone = Rc::clone(&service);
            entry.buffer().connect_changed(move |buffer| {
                if let Some(view) = view_weak.upgrade() {
                    let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false).to_string();
                    view.check_emoji_query(&text, &service_clone);
                }
            });
        }

        // === Photo sending handlers ===

        // Note: Drag & drop on message list is set up in load_chat()

        // Attach "Photo or Video" button handler
        if let (Some(photo_btn), Some(popover)) = (
            imp.attach_photo_button.borrow().as_ref(),
            imp.attach_popover.borrow().as_ref(),
        ) {
            let view_weak = self.downgrade();
            let service_clone = Rc::clone(&service);
            let popover_clone = popover.clone();
            photo_btn.connect_clicked(move |_| {
                popover_clone.popdown();
                if let Some(view) = view_weak.upgrade() {
                    let chat_id = *view.imp().current_chat_id.borrow();
                    if chat_id != 0 {
                        let view_clone = view.clone();
                        let service = Rc::clone(&service_clone);
                        glib::MainContext::default().spawn_local(async move {
                            if let Ok(paths) = Self::open_photo_file_chooser().await {
                                if !paths.is_empty() {
                                    crate::photo_send_dialog::show_photo_send_dialog(
                                        &view_clone,
                                        paths,
                                        move |result| {
                                            Self::send_photos(&service, chat_id, result);
                                        },
                                    );
                                }
                            }
                        });
                    }
                }
            });
        }

        // Paste handler for images on entry
        if let Some(entry) = imp.entry.borrow().as_ref() {
            let paste_controller = gtk::EventControllerKey::new();
            let view_weak = self.downgrade();
            let service_clone = Rc::clone(&service);
            paste_controller.connect_key_pressed(move |_, key, _, modifiers| {
                if key == gtk::gdk::Key::v && modifiers.contains(gtk::gdk::ModifierType::CONTROL_MASK) {
                    if let Some(view) = view_weak.upgrade() {
                        let chat_id = *view.imp().current_chat_id.borrow();
                        if chat_id != 0 {
                            let display = gtk::gdk::Display::default().unwrap();
                            let clipboard = display.clipboard();
                            let view_clone = view.clone();
                            let service = Rc::clone(&service_clone);
                            clipboard.read_texture_async(
                                None::<&gio::Cancellable>,
                                move |result| {
                                    if let Ok(Some(texture)) = result {
                                        if let Some(path) = Self::save_texture_to_temp(&texture) {
                                            crate::photo_send_dialog::show_photo_send_dialog(
                                                &view_clone,
                                                vec![path],
                                                move |result| {
                                                    Self::send_photos(&service, chat_id, result);
                                                },
                                            );
                                        }
                                    }
                                },
                            );
                        }
                    }
                }
                glib::Propagation::Proceed
            });
            entry.add_controller(paste_controller);
        }
    }

    pub fn load_chat(&self, chat: &Chat) {
        let imp = self.imp();

        // Save current chat's scrolled window to cache before switching
        let old_chat_id = *imp.current_chat_id.borrow();
        if old_chat_id != 0 {
            if let (Some(sw), Some(ml)) = (
                imp.scrolled_window.borrow_mut().take(),
                imp.message_list.borrow_mut().take(),
            ) {
                // Remove scrolled window from ChatView (keeps it alive)
                self.remove(&sw);

                let cache_entry = ChatCache {
                    scrolled_window: sw,
                    message_list: ml,
                    messages: imp.messages.borrow().clone(),
                    oldest_message_id: *imp.oldest_message_id.borrow(),
                };
                imp.chat_cache.borrow_mut().insert(old_chat_id, cache_entry);
            }
        }

        // Update current chat state
        let is_group = matches!(chat.kind, ChatKind::Group { .. } | ChatKind::Supergroup { .. });
        let is_channel = matches!(chat.kind, ChatKind::Supergroup { is_channel: true, .. });
        *imp.is_group.borrow_mut() = is_group;
        *imp.is_saved_messages.borrow_mut() = chat.is_saved_messages;
        *imp.is_channel.borrow_mut() = is_channel;
        *imp.current_chat_id.borrow_mut() = chat.id;
        *imp.last_read_outbox_message_id.borrow_mut() = chat.last_read_outbox_message_id;

        // Toggle input vs channel bar based on permissions
        if let Some(input_container) = imp.input_container.borrow().as_ref() {
            input_container.set_visible(chat.can_send_messages);
        }
        if let Some(channel_bar) = imp.channel_bar.borrow().as_ref() {
            channel_bar.set_visible(!chat.can_send_messages);
        }

        // Set mute button state
        *imp.is_muted.borrow_mut() = chat.is_muted;
        if let Some(mute_button) = imp.mute_button.borrow().as_ref() {
            if chat.is_muted {
                mute_button.set_icon_name("audio-volume-muted-symbolic");
                mute_button.set_label("Unmute");
            } else {
                mute_button.set_icon_name("audio-volume-high-symbolic");
                mute_button.set_label("Mute");
            }
        }

        // Check if we have cached scrolled window for this chat
        let cached = imp.chat_cache.borrow_mut().remove(&chat.id);

        if let Some(cache) = cached {
            // Restore cached scrolled window - instant with scroll position preserved!
            *imp.messages.borrow_mut() = cache.messages;
            *imp.oldest_message_id.borrow_mut() = cache.oldest_message_id;
            *imp.is_loading_history.borrow_mut() = false;
            *imp.scrolled_window.borrow_mut() = Some(cache.scrolled_window.clone());
            *imp.message_list.borrow_mut() = Some(cache.message_list);

            // Re-attach scrolled window to ChatView (prepend so it's before typing label)
            self.prepend(&cache.scrolled_window);
        } else {
            // Create fresh scrolled window and load from TDLib
            imp.messages.borrow_mut().clear();
            *imp.oldest_message_id.borrow_mut() = 0;
            *imp.is_loading_history.borrow_mut() = false;

            // Create new message list
            let message_list = gtk::Box::new(gtk::Orientation::Vertical, 0);
            message_list.set_margin_start(8);
            message_list.set_margin_end(8);
            message_list.set_margin_top(8);
            message_list.set_margin_bottom(8);
            message_list.set_valign(gtk::Align::End);
            message_list.set_vexpand(true);

            // Create new scrolled window
            let scrolled = gtk::ScrolledWindow::new();
            scrolled.set_vexpand(true);
            scrolled.set_child(Some(&message_list));
            scrolled.add_css_class("chat-messages");

            // Set up infinite scroll
            self.setup_infinite_scroll(&scrolled);

            // Set up drag & drop
            self.setup_message_list_drop_target(&message_list);

            *imp.message_list.borrow_mut() = Some(message_list);
            *imp.scrolled_window.borrow_mut() = Some(scrolled.clone());

            // Add to ChatView (prepend so it's before typing label)
            self.prepend(&scrolled);

            // Request from TDLib
            if let Some(service) = imp.service.borrow().as_ref() {
                service.get_chat_history(chat.id, 0, 50);
            }
        }

        // Always tell TDLib we're viewing this chat (for read receipts)
        if let Some(service) = imp.service.borrow().as_ref() {
            service.open_chat(chat.id);
        }

        // Clear typing indicator
        self.clear_typing_indicator();
    }

    /// Handles a chat action (typing, recording, etc.).
    fn handle_chat_action(
        &self,
        user_id: i64,
        action: Option<crate::telegram::ChatAction>,
        service: &Rc<TelegramService>,
    ) {
        let imp = self.imp();

        // Get user name
        let user_name = service.get_user(user_id)
            .map(|u| u.first_name.clone())
            .unwrap_or_else(|| "Someone".to_string());

        let mut typing_users = imp.typing_users.borrow_mut();

        if action.is_some() {
            // User is doing something - add/update them
            // Cancel existing timeout if any
            if let Some((_, old_source_id)) = typing_users.remove(&user_id) {
                if let Some(source_id) = old_source_id {
                    source_id.remove();
                }
            }

            // Set up timeout to remove this user after 5 seconds
            let view_weak = self.downgrade();
            let timeout_id = glib::timeout_add_local_once(
                std::time::Duration::from_secs(5),
                move || {
                    if let Some(view) = view_weak.upgrade() {
                        view.remove_typing_user(user_id);
                    }
                },
            );

            typing_users.insert(user_id, (user_name, Some(timeout_id)));
        } else {
            // Action cancelled - remove user
            if let Some((_, old_source_id)) = typing_users.remove(&user_id) {
                if let Some(source_id) = old_source_id {
                    source_id.remove();
                }
            }
        }

        drop(typing_users);
        self.update_typing_indicator();
    }

    /// Removes a user from the typing indicator.
    fn remove_typing_user(&self, user_id: i64) {
        let mut typing_users = self.imp().typing_users.borrow_mut();
        if let Some((_, Some(source_id))) = typing_users.remove(&user_id) {
            source_id.remove();
        }
        drop(typing_users);
        self.update_typing_indicator();
    }

    /// Updates the typing indicator label based on current typing users.
    fn update_typing_indicator(&self) {
        let imp = self.imp();
        let typing_users = imp.typing_users.borrow();

        if let Some(typing_label) = imp.typing_label.borrow().as_ref() {
            if typing_users.is_empty() {
                typing_label.set_visible(false);
            } else {
                let names: Vec<&str> = typing_users
                    .values()
                    .map(|(name, _)| name.as_str())
                    .collect();

                let text = match names.len() {
                    1 => format!("{} is typing...", names[0]),
                    2 => format!("{} and {} are typing...", names[0], names[1]),
                    n => format!("{} and {} others are typing...", names[0], n - 1),
                };

                typing_label.set_label(&text);
                typing_label.set_visible(true);
            }
        }
    }

    /// Clears all typing users and hides the indicator.
    fn clear_typing_indicator(&self) {
        let imp = self.imp();

        // Cancel all timeouts
        let mut typing_users = imp.typing_users.borrow_mut();
        for (_, (_, source_id)) in typing_users.drain() {
            if let Some(id) = source_id {
                id.remove();
            }
        }
        drop(typing_users);

        // Hide the label
        if let Some(typing_label) = imp.typing_label.borrow().as_ref() {
            typing_label.set_visible(false);
        }
    }

    // === Widget setup helpers ===

    /// Sets up infinite scroll on a scrolled window.
    fn setup_infinite_scroll(&self, scrolled: &gtk::ScrolledWindow) {
        let view_weak = self.downgrade();
        scrolled.vadjustment().connect_value_changed(move |adj| {
            let scroll_top = adj.value();
            if let Some(view) = view_weak.upgrade() {
                let imp = view.imp();
                if let Some(message_list) = imp.message_list.borrow().as_ref() {
                    // Count messages above the current scroll position
                    let mut messages_above = 0;
                    let mut child = message_list.first_child();
                    while let Some(widget) = child {
                        if let Some(bounds) = widget.compute_bounds(message_list) {
                            if (bounds.y() + bounds.height()) as f64 <= scroll_top {
                                messages_above += 1;
                            }
                        }
                        child = widget.next_sibling();
                    }

                    if messages_above < 20 {
                        view.load_more_history();
                    }
                }
            }
        });
    }

    /// Sets up drag & drop for photo sending on a message list widget.
    fn setup_message_list_drop_target(&self, message_list: &gtk::Box) {
        let drop_target = gtk::DropTarget::new(gtk::gdk::FileList::static_type(), gtk::gdk::DragAction::COPY);
        let view_weak = self.downgrade();
        drop_target.connect_drop(move |_, value, _, _| {
            if let Ok(file_list) = value.get::<gtk::gdk::FileList>() {
                let paths: Vec<std::path::PathBuf> = file_list.files()
                    .iter()
                    .filter_map(|f| f.path())
                    .filter(|p| crate::photo_send_dialog::is_image_file(p))
                    .collect();
                if !paths.is_empty() {
                    if let Some(view) = view_weak.upgrade() {
                        let chat_id = *view.imp().current_chat_id.borrow();
                        if chat_id != 0 {
                            if let Some(service) = view.imp().service.borrow().clone() {
                                crate::photo_send_dialog::show_photo_send_dialog(
                                    &view,
                                    paths,
                                    move |result| {
                                        Self::send_photos(&service, chat_id, result);
                                    },
                                );
                            }
                        }
                    }
                }
            }
            true
        });
        message_list.add_controller(drop_target);
    }

    /// Sends photos via TDLib based on the dialog result.
    fn send_photos(service: &Rc<TelegramService>, chat_id: i64, result: crate::photo_send_dialog::PhotoSendResult) {
        let paths: Vec<String> = result.paths.iter()
            .filter_map(|p| p.to_str().map(|s| s.to_string()))
            .collect();

        if paths.is_empty() {
            return;
        }

        if result.compress {
            // Send as compressed photos
            if paths.len() == 1 {
                service.send_photo(chat_id, &paths[0], &result.caption, None);
            } else {
                service.send_photo_album(chat_id, &paths, &result.caption);
            }
        } else {
            // Send as uncompressed documents
            if paths.len() == 1 {
                service.send_document(chat_id, &paths[0], &result.caption, None);
            } else {
                service.send_document_album(chat_id, &paths, &result.caption);
            }
        }
    }

    /// Opens a file chooser via XDG portal for selecting photos.
    async fn open_photo_file_chooser() -> Result<Vec<std::path::PathBuf>, ashpd::Error> {
        use ashpd::desktop::file_chooser::{FileFilter, OpenFileRequest};
        use ashpd::WindowIdentifier;

        let filter = FileFilter::new("Images")
            .glob("*.png")
            .glob("*.jpg")
            .glob("*.jpeg")
            .glob("*.webp")
            .glob("*.gif")
            .glob("*.bmp");

        let response = OpenFileRequest::default()
            .identifier(WindowIdentifier::default())
            .title("Select Photos")
            .accept_label("Select")
            .multiple(true)
            .filter(filter)
            .send()
            .await?
            .response()?;

        let paths = response.uris()
            .iter()
            .filter_map(|uri| {
                uri.to_file_path().ok()
            })
            .collect();

        Ok(paths)
    }

    /// Saves a texture from clipboard to a temporary file.
    fn save_texture_to_temp(texture: &gtk::gdk::Texture) -> Option<std::path::PathBuf> {
        use std::io::Write;

        // Save as PNG to temp file
        let temp_dir = std::env::temp_dir();
        let filename = format!("yam_paste_{}.png", std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis());
        let path = temp_dir.join(filename);

        // Get texture data and save as PNG
        let bytes = texture.save_to_png_bytes();
        if let Ok(mut file) = std::fs::File::create(&path) {
            if file.write_all(&bytes).is_ok() {
                return Some(path);
            }
        }

        None
    }
}
