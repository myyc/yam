use adw::prelude::*;
use adw::subclass::prelude::*;
use gtk::{gio, glib};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::chat_row::ChatRow;
use crate::chat_view::ChatView;
use crate::new_chat_dialog::show_new_chat_dialog;
use crate::media_viewer::MediaViewer;
use crate::settings_window::show_settings;
use crate::telegram::{Chat, ChatKind, TelegramService, UserStatus};

mod imp {
    use super::*;
    use std::cell::Cell;

    /// Pending forward data: (from_chat_id, messages as Vec<(id, preview)>)
    pub type PendingForward = Option<(i64, Vec<(i64, String)>)>;

    #[derive(Default)]
    pub struct YamWindow {
        pub paned: RefCell<Option<gtk::Paned>>,
        pub chat_list: RefCell<Option<gtk::ListBox>>,
        pub chat_view: RefCell<Option<ChatView>>,
        pub current_chat: RefCell<Option<Chat>>,
        pub chats: RefCell<HashMap<i64, Chat>>,
        pub service: RefCell<Option<Rc<TelegramService>>>,
        pub media_viewer: RefCell<Option<MediaViewer>>,
        pub sidebar_compact: Cell<bool>,
        pub sidebar_header: RefCell<Option<gtk::Box>>,
        pub search_entry: RefCell<Option<gtk::SearchEntry>>,
        pub chat_title_label: RefCell<Option<gtk::Label>>,
        pub chat_subtitle_label: RefCell<Option<gtk::Label>>,
        pub title_button: RefCell<Option<gtk::Button>>,
        pub last_chat_restored: Cell<bool>,
        pub pending_forward: RefCell<PendingForward>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for YamWindow {
        const NAME: &'static str = "YamWindow";
        type Type = super::YamWindow;
        type ParentType = adw::ApplicationWindow;
    }

    impl ObjectImpl for YamWindow {
        fn constructed(&self) {
            self.parent_constructed();
            let obj = self.obj();
            obj.setup_ui();
            obj.setup_actions();
        }
    }

    impl WidgetImpl for YamWindow {}
    impl WindowImpl for YamWindow {}
    impl ApplicationWindowImpl for YamWindow {}
    impl AdwApplicationWindowImpl for YamWindow {}
}

glib::wrapper! {
    pub struct YamWindow(ObjectSubclass<imp::YamWindow>)
        @extends adw::ApplicationWindow, gtk::ApplicationWindow, gtk::Window, gtk::Widget,
        @implements gio::ActionGroup, gio::ActionMap;
}

impl YamWindow {
    pub fn new(app: &adw::Application) -> Self {
        glib::Object::builder()
            .property("application", app)
            .property("title", "Yam")
            .property("default-width", 900)
            .property("default-height", 600)
            .build()
    }

    fn setup_ui(&self) {
        let imp = self.imp();

        // Minimum width before collapsing to compact mode
        const COMPACT_THRESHOLD: i32 = 200;
        const MIN_SIDEBAR_WIDTH: i32 = 72;  // Avatar + padding
        const DEFAULT_SIDEBAR_WIDTH: i32 = 300;

        // Create resizable paned layout
        let paned = gtk::Paned::new(gtk::Orientation::Horizontal);
        paned.set_shrink_start_child(false);
        paned.set_shrink_end_child(false);
        paned.set_resize_start_child(false);
        paned.set_resize_end_child(true);
        paned.set_position(DEFAULT_SIDEBAR_WIDTH);

        // === SIDEBAR ===
        let sidebar_container = gtk::Box::new(gtk::Orientation::Vertical, 0);
        sidebar_container.set_width_request(MIN_SIDEBAR_WIDTH);

        // Header bar content (will toggle between full and compact)
        let sidebar_header = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        sidebar_header.set_margin_start(8);
        sidebar_header.set_margin_end(8);
        sidebar_header.set_margin_top(8);
        sidebar_header.set_margin_bottom(8);

        // New chat button
        let new_chat_button = gtk::Button::from_icon_name("list-add-symbolic");
        new_chat_button.set_tooltip_text(Some("New Chat"));
        new_chat_button.add_css_class("flat");
        let window_weak = self.downgrade();
        new_chat_button.connect_clicked(move |btn| {
            let service = window_weak.upgrade()
                .and_then(|w| w.imp().service.borrow().clone());
            show_new_chat_dialog(btn, service);
        });

        // Title label (hidden in compact mode)
        let title_label = gtk::Label::new(Some("Yam"));
        title_label.add_css_class("title");
        title_label.set_hexpand(true);
        title_label.set_halign(gtk::Align::Start);
        title_label.set_margin_start(8);

        // Settings button
        let settings_button = gtk::Button::from_icon_name("emblem-system-symbolic");
        settings_button.set_tooltip_text(Some("Settings"));
        settings_button.add_css_class("flat");
        let window_weak2 = self.downgrade();
        settings_button.connect_clicked(move |btn| {
            let service = window_weak2.upgrade()
                .and_then(|w| w.imp().service.borrow().clone());
            show_settings(btn, service);
        });

        sidebar_header.append(&new_chat_button);
        sidebar_header.append(&title_label);
        sidebar_header.append(&settings_button);

        // Search entry (hidden in compact mode)
        let search_entry = gtk::SearchEntry::new();
        search_entry.set_placeholder_text(Some("Search..."));
        search_entry.set_margin_start(8);
        search_entry.set_margin_end(8);
        search_entry.set_margin_bottom(8);

        // Chat list
        let chat_list = gtk::ListBox::new();
        chat_list.set_selection_mode(gtk::SelectionMode::Single);
        chat_list.add_css_class("navigation-sidebar");

        // Sort: pinned first, then by last message timestamp (newest first)
        let window_weak = self.downgrade();
        chat_list.set_sort_func(move |row1, row2| {
            let Some(window) = window_weak.upgrade() else {
                return gtk::Ordering::Equal;
            };
            let chats = window.imp().chats.borrow();

            let chat1 = row1.downcast_ref::<ChatRow>()
                .and_then(|r| chats.get(&r.chat_id()));
            let chat2 = row2.downcast_ref::<ChatRow>()
                .and_then(|r| chats.get(&r.chat_id()));

            match (chat1, chat2) {
                (Some(c1), Some(c2)) => {
                    // Pinned chats come first
                    match (c1.is_pinned, c2.is_pinned) {
                        (true, false) => gtk::Ordering::Smaller,
                        (false, true) => gtk::Ordering::Larger,
                        _ => {
                            // Then sort by last message date (newest first)
                            let t1 = c1.last_message.as_ref().map(|m| m.date).unwrap_or(0);
                            let t2 = c2.last_message.as_ref().map(|m| m.date).unwrap_or(0);
                            t2.cmp(&t1).into()
                        }
                    }
                }
                _ => gtk::Ordering::Equal,
            }
        });

        // Connect search filtering
        let chat_list_clone = chat_list.clone();
        search_entry.connect_search_changed(move |entry| {
            let search_text = entry.text().to_lowercase();
            chat_list_clone.set_filter_func(move |row| {
                if search_text.is_empty() {
                    return true;
                }
                let name = row.widget_name();
                name.to_lowercase().contains(&search_text)
            });
        });

        // Enter in search: select first filtered result, clear search, focus message entry
        let chat_list_for_activate = chat_list.clone();
        let window_weak_for_search = self.downgrade();
        search_entry.connect_activate(move |entry| {
            let search_text = entry.text().to_lowercase();

            // Find first row matching the filter
            let mut child = chat_list_for_activate.first_child();
            while let Some(widget) = child {
                if let Some(row) = widget.downcast_ref::<gtk::ListBoxRow>() {
                    let name = row.widget_name().to_lowercase();
                    if search_text.is_empty() || name.contains(&search_text) {
                        chat_list_for_activate.select_row(Some(row));
                        break;
                    }
                }
                child = widget.next_sibling();
            }

            // Clear search
            entry.set_text("");

            // Focus message entry
            if let Some(window) = window_weak_for_search.upgrade() {
                if let Some(chat_view) = window.imp().chat_view.borrow().as_ref() {
                    chat_view.focus_entry();
                }
            }
        });

        // Esc in search: clear search and focus message entry
        let window_weak_for_esc = self.downgrade();
        search_entry.connect_stop_search(move |entry| {
            entry.set_text("");

            if let Some(window) = window_weak_for_esc.upgrade() {
                if let Some(chat_view) = window.imp().chat_view.borrow().as_ref() {
                    chat_view.focus_entry();
                }
            }
        });

        // Scrolled window for chat list
        let scrolled = gtk::ScrolledWindow::new();
        scrolled.set_vexpand(true);
        scrolled.set_child(Some(&chat_list));

        sidebar_container.append(&sidebar_header);
        sidebar_container.append(&search_entry);
        sidebar_container.append(&scrolled);

        // === CONTENT ===
        let content_toolbar = adw::ToolbarView::new();

        let content_header = adw::HeaderBar::new();

        // Clickable title button
        let title_button = gtk::Button::new();
        title_button.add_css_class("flat");
        title_button.set_sensitive(false);

        // Outer box: title area + chevron
        let title_outer_box = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        title_outer_box.set_halign(gtk::Align::Center);

        // Inner box: title + subtitle stacked vertically
        let title_inner_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
        title_inner_box.set_halign(gtk::Align::Center);

        let chat_title = gtk::Label::new(Some("Select a chat"));
        chat_title.add_css_class("title");

        let chat_subtitle = gtk::Label::new(None);
        chat_subtitle.add_css_class("dim-label");
        chat_subtitle.add_css_class("caption");
        chat_subtitle.set_visible(false);

        title_inner_box.append(&chat_title);
        title_inner_box.append(&chat_subtitle);

        let chevron = gtk::Image::from_icon_name("go-down-symbolic");
        chevron.add_css_class("dim-label");

        title_outer_box.append(&title_inner_box);
        title_outer_box.append(&chevron);
        title_button.set_child(Some(&title_outer_box));

        content_header.set_title_widget(Some(&title_button));

        let chat_view = ChatView::new();

        content_toolbar.add_top_bar(&content_header);
        content_toolbar.set_content(Some(&chat_view));

        // Set up paned
        paned.set_start_child(Some(&sidebar_container));
        paned.set_end_child(Some(&content_toolbar));

        // Track sidebar width changes for compact mode
        let title_label_clone = title_label.clone();
        let search_entry_clone = search_entry.clone();
        let window_weak = self.downgrade();
        paned.connect_position_notify(move |paned| {
            let pos = paned.position();
            let compact = pos < COMPACT_THRESHOLD;

            if let Some(window) = window_weak.upgrade() {
                let was_compact = window.imp().sidebar_compact.get();
                if compact != was_compact {
                    window.imp().sidebar_compact.set(compact);

                    // Toggle visibility of text elements
                    title_label_clone.set_visible(!compact);
                    search_entry_clone.set_visible(!compact);

                    // Rebuild chat rows for new mode
                    window.rebuild_chat_rows(compact);
                }
            }
        });

        // Wrap in overlay for media viewer
        let overlay = gtk::Overlay::new();
        overlay.set_child(Some(&paned));

        // Media viewer (hidden by default)
        let media_viewer = MediaViewer::new();
        media_viewer.set_visible(false);
        overlay.add_overlay(&media_viewer);

        self.set_content(Some(&overlay));

        // Store references
        *imp.paned.borrow_mut() = Some(paned);
        *imp.chat_list.borrow_mut() = Some(chat_list.clone());
        *imp.chat_view.borrow_mut() = Some(chat_view.clone());
        *imp.media_viewer.borrow_mut() = Some(media_viewer);
        *imp.sidebar_header.borrow_mut() = Some(sidebar_header);
        *imp.search_entry.borrow_mut() = Some(search_entry);
        *imp.chat_title_label.borrow_mut() = Some(chat_title.clone());
        *imp.chat_subtitle_label.borrow_mut() = Some(chat_subtitle.clone());
        *imp.title_button.borrow_mut() = Some(title_button.clone());

        // Connect row selection
        let chat_view_clone = chat_view;
        let window_weak = self.downgrade();
        let chat_title_clone = chat_title;
        let chat_subtitle_clone = chat_subtitle;
        let title_button_clone = title_button.clone();

        chat_list.connect_row_selected(move |_, row| {
            if let Some(row) = row {
                if let Some(window) = window_weak.upgrade() {
                    let chat_id = row.downcast_ref::<ChatRow>()
                        .map(|r| r.chat_id())
                        .unwrap_or(0);

                    if let Some(chat) = window.imp().chats.borrow().get(&chat_id) {
                        chat_view_clone.load_chat(chat);
                        chat_title_clone.set_label(&chat.title);
                        title_button_clone.set_sensitive(true);

                        // Update subtitle with user status for private chats
                        if let Some(status) = window.get_user_status_for_chat(chat) {
                            let status_text = status.display_text();
                            if !status_text.is_empty() {
                                chat_subtitle_clone.set_label(&status_text);
                                chat_subtitle_clone.set_visible(true);
                            } else {
                                chat_subtitle_clone.set_visible(false);
                            }
                        } else {
                            chat_subtitle_clone.set_visible(false);
                        }

                        // Store current chat
                        *window.imp().current_chat.borrow_mut() = Some(chat.clone());

                        // Save as last opened chat
                        crate::state::save_last_chat(chat_id);

                        // Check for pending forward and apply it
                        if let Some((from_chat_id, messages)) = window.imp().pending_forward.borrow_mut().take() {
                            chat_view_clone.start_forward(from_chat_id, messages);
                        } else {
                            // Focus the message entry (only if not starting a forward)
                            chat_view_clone.focus_entry();
                        }
                    }
                }
            }
        });

        // Connect title button to show chat info
        let window_weak = self.downgrade();
        title_button.connect_clicked(move |btn| {
            if let Some(window) = window_weak.upgrade() {
                if let Some(chat) = window.imp().current_chat.borrow().as_ref() {
                    let service = window.imp().service.borrow().clone();
                    crate::chat_info_dialog::show_chat_info(btn, chat, service);
                }
            }
        });
    }

    /// Rebuilds all chat rows for the given compact mode.
    fn rebuild_chat_rows(&self, compact: bool) {
        let imp = self.imp();
        let chats: Vec<Chat> = imp.chats.borrow().values().cloned().collect();

        // Remember currently selected chat ID
        let selected_chat_id = imp.current_chat.borrow().as_ref().map(|c| c.id);

        if let Some(chat_list) = imp.chat_list.borrow().as_ref() {
            // Remove all rows
            while let Some(child) = chat_list.first_child() {
                chat_list.remove(&child);
            }

            // Re-add with new mode
            let mut selected_row: Option<ChatRow> = None;
            for chat in chats {
                let user_status = self.get_user_status_for_chat(&chat);
                let row = ChatRow::new_with_options(&chat, compact, user_status);
                let search_name = if chat.is_saved_messages { "Saved Messages" } else { &chat.title };
                row.set_widget_name(search_name);
                chat_list.append(&row);

                // Track the row that should be selected
                if Some(chat.id) == selected_chat_id {
                    selected_row = Some(row);
                }
            }

            chat_list.invalidate_sort();

            // Restore selection
            if let Some(row) = selected_row {
                chat_list.select_row(Some(&row));
            }
        }
    }

    /// Sets the TelegramService and subscribes to updates.
    pub fn set_service(&self, service: Rc<TelegramService>) {
        let imp = self.imp();
        *imp.service.borrow_mut() = Some(Rc::clone(&service));

        // Set service on chat view for message loading
        if let Some(chat_view) = imp.chat_view.borrow().as_ref() {
            chat_view.set_service(Rc::clone(&service));
        }

        // Subscribe to chat updates
        let window_weak = self.downgrade();
        service.connect_chat_update(Box::new(move |chat| {
            if let Some(window) = window_weak.upgrade() {
                window.on_chat_update(chat);
            }
        }));

        // Subscribe to file updates (for avatar downloads)
        let window_weak = self.downgrade();
        service.connect_file_update(Box::new(move |file_id, local_path| {
            if let Some(path) = local_path {
                if let Some(window) = window_weak.upgrade() {
                    window.on_file_update(file_id, &path);
                }
            }
        }));

        // Subscribe to user status updates (for header subtitle and chat row indicators)
        let window_weak = self.downgrade();
        service.connect_user_status(Box::new(move |user_id, status| {
            if let Some(window) = window_weak.upgrade() {
                window.on_user_status_update(user_id, status);
            }
        }));

        // Load initial chats
        service.load_chats(100);
    }

    /// Gets the user status for a private chat, if available.
    fn get_user_status_for_chat(&self, chat: &Chat) -> Option<UserStatus> {
        if let ChatKind::Private { user_id } = chat.kind {
            if let Some(service) = self.imp().service.borrow().as_ref() {
                if let Some(user) = service.get_user(user_id) {
                    return Some(user.status);
                }
            }
        }
        None
    }

    fn on_user_status_update(&self, user_id: i64, status: UserStatus) {
        let imp = self.imp();

        // Update header subtitle if current chat is a private chat with this user
        if let Some(ref current_chat) = *imp.current_chat.borrow() {
            if let ChatKind::Private { user_id: chat_user_id } = current_chat.kind {
                if chat_user_id == user_id {
                    if let Some(subtitle_label) = imp.chat_subtitle_label.borrow().as_ref() {
                        let status_text = status.display_text();
                        if !status_text.is_empty() {
                            subtitle_label.set_label(&status_text);
                            subtitle_label.set_visible(true);
                        } else {
                            subtitle_label.set_visible(false);
                        }
                    }
                }
            }
        }

        // Find and update the chat row for this user's private chat
        let compact = imp.sidebar_compact.get();
        let mut chat_to_update: Option<Chat> = None;

        for chat in imp.chats.borrow().values() {
            if let ChatKind::Private { user_id: chat_user_id } = chat.kind {
                if chat_user_id == user_id {
                    chat_to_update = Some(chat.clone());
                    break;
                }
            }
        }

        if let Some(chat) = chat_to_update {
            if let Some(chat_list) = imp.chat_list.borrow().as_ref() {
                let mut row_opt = chat_list.first_child();
                while let Some(widget) = row_opt {
                    if let Some(chat_row) = widget.downcast_ref::<ChatRow>() {
                        if chat_row.chat_id() == chat.id {
                            let was_selected = chat_row.is_selected();
                            let search_name = if chat.is_saved_messages { "Saved Messages".to_string() } else { chat.title.clone() };

                            let new_row = ChatRow::new_with_options(&chat, compact, Some(status));
                            new_row.set_widget_name(&search_name);
                            let index = chat_row.index();
                            chat_list.remove(chat_row);
                            chat_list.insert(&new_row, index);

                            if was_selected {
                                chat_list.select_row(Some(&new_row));
                            }
                            break;
                        }
                    }
                    row_opt = widget.next_sibling();
                }
            }
        }
    }

    fn on_chat_update(&self, chat: Chat) {
        let imp = self.imp();

        // Store/update chat in our map
        let chat_id = chat.id;
        let is_new = !imp.chats.borrow().contains_key(&chat_id);
        imp.chats.borrow_mut().insert(chat_id, chat.clone());

        // Download avatar if needed
        if let Some(ref avatar) = chat.avatar {
            if !avatar.is_downloaded && avatar.id != 0 {
                if let Some(service) = imp.service.borrow().as_ref() {
                    service.download_file(avatar.id, 1); // Low priority for avatars
                }
            }
        }

        // Pre-fetch messages when new chat appears (populates TDLib's local cache)
        if is_new {
            if let Some(service) = imp.service.borrow().as_ref() {
                service.prefetch_chat_history(chat_id);
            }
        }

        let compact = imp.sidebar_compact.get();

        let user_status = self.get_user_status_for_chat(&chat);

        if let Some(chat_list) = imp.chat_list.borrow().as_ref() {
            let search_name = if chat.is_saved_messages { "Saved Messages".to_string() } else { chat.title.clone() };

            if is_new {
                // Add new row
                let row = ChatRow::new_with_options(&chat, compact, user_status);
                row.set_widget_name(&search_name);
                chat_list.append(&row);
            } else {
                // Update existing row
                let mut row_opt = chat_list.first_child();
                while let Some(widget) = row_opt {
                    if let Some(chat_row) = widget.downcast_ref::<ChatRow>() {
                        if chat_row.chat_id() == chat_id {
                            // Check if this row is currently selected
                            let was_selected = chat_row.is_selected();

                            // Rebuild the row content
                            let new_row = ChatRow::new_with_options(&chat, compact, user_status);
                            new_row.set_widget_name(&search_name);
                            let index = chat_row.index();
                            chat_list.remove(chat_row);
                            chat_list.insert(&new_row, index);

                            // Restore selection if it was selected
                            if was_selected {
                                chat_list.select_row(Some(&new_row));
                            }
                            break;
                        }
                    }
                    row_opt = widget.next_sibling();
                }
            }

            // Re-sort after any update
            chat_list.invalidate_sort();

            // Restore last chat on first load
            if is_new && !imp.last_chat_restored.get() {
                if let Some(last_chat_id) = crate::state::load_last_chat() {
                    if chat_id == last_chat_id {
                        imp.last_chat_restored.set(true);

                        // Fetch history for the restored chat
                        if let Some(service) = imp.service.borrow().as_ref() {
                            service.get_chat_history(last_chat_id, 0, 50);
                        }

                        // Find and select the row
                        let mut child = chat_list.first_child();
                        while let Some(widget) = child {
                            if let Some(chat_row) = widget.downcast_ref::<ChatRow>() {
                                if chat_row.chat_id() == last_chat_id {
                                    chat_list.select_row(Some(chat_row));
                                    break;
                                }
                            }
                            child = widget.next_sibling();
                        }
                    }
                }
            }
        }
    }

    fn on_file_update(&self, file_id: i32, local_path: &str) {
        let imp = self.imp();

        // Check if this file is an avatar for any chat
        let mut updated_chat: Option<Chat> = None;
        {
            let mut chats = imp.chats.borrow_mut();
            for chat in chats.values_mut() {
                if let Some(ref mut avatar) = chat.avatar {
                    if avatar.id == file_id {
                        avatar.local_path = Some(local_path.to_string());
                        avatar.is_downloaded = true;
                        updated_chat = Some(chat.clone());
                        break;
                    }
                }
            }
        }

        // Refresh the chat row if we found a match
        if let Some(chat) = updated_chat {
            let compact = imp.sidebar_compact.get();
            let user_status = self.get_user_status_for_chat(&chat);
            if let Some(chat_list) = imp.chat_list.borrow().as_ref() {
                let search_name = if chat.is_saved_messages { "Saved Messages".to_string() } else { chat.title.clone() };
                // Find and update the row
                let mut row_opt = chat_list.first_child();
                while let Some(widget) = row_opt {
                    if let Some(chat_row) = widget.downcast_ref::<ChatRow>() {
                        if chat_row.chat_id() == chat.id {
                            // Check if this row is currently selected
                            let was_selected = chat_row.is_selected();

                            // Rebuild the row content
                            let new_row = ChatRow::new_with_options(&chat, compact, user_status);
                            new_row.set_widget_name(&search_name);
                            let index = chat_row.index();
                            chat_list.remove(chat_row);
                            chat_list.insert(&new_row, index);

                            // Restore selection if it was selected
                            if was_selected {
                                chat_list.select_row(Some(&new_row));
                            }
                            break;
                        }
                    }
                    row_opt = widget.next_sibling();
                }
            }
        }
    }

    /// Shows media in the fullscreen viewer by message ID.
    pub fn show_media(&self, message_id: i64) {
        let imp = self.imp();

        // Get media items from ChatView
        let media_items = if let Some(chat_view) = imp.chat_view.borrow().as_ref() {
            chat_view.get_media_items()
        } else {
            return;
        };

        if media_items.is_empty() {
            return;
        }

        if let Some(viewer) = imp.media_viewer.borrow().as_ref() {
            viewer.show_media_by_id(media_items, message_id);
        }
    }

    fn setup_actions(&self) {
        // Action to show media in fullscreen viewer (takes message_id)
        let action = gio::SimpleAction::new("show-media", Some(&i64::static_variant_type()));
        let window_weak = self.downgrade();
        action.connect_activate(move |_, param| {
            if let Some(window) = window_weak.upgrade() {
                if let Some(message_id) = param.and_then(|p| p.get::<i64>()) {
                    window.show_media(message_id);
                }
            }
        });
        self.add_action(&action);

        // Action to focus search (Ctrl+K)
        let focus_search_action = gio::SimpleAction::new("focus-search", None);
        let window_weak = self.downgrade();
        focus_search_action.connect_activate(move |_, _| {
            if let Some(window) = window_weak.upgrade() {
                if let Some(search) = window.imp().search_entry.borrow().as_ref() {
                    search.grab_focus();
                }
            }
        });
        self.add_action(&focus_search_action);
        // Note: Ctrl+K accelerator is set in application.rs after window creation

        // Action to navigate to a chat and start forwarding
        // Variant type: (xxa(xs)) = (from_chat_id, target_chat_id, [(msg_id, preview)])
        let navigate_forward_action = gio::SimpleAction::new(
            "navigate-and-forward",
            Some(&<(i64, i64, Vec<(i64, String)>)>::static_variant_type()),
        );
        let window_weak = self.downgrade();
        navigate_forward_action.connect_activate(move |_, param| {
            if let Some(window) = window_weak.upgrade() {
                if let Some(data) = param.and_then(|p| p.get::<(i64, i64, Vec<(i64, String)>)>()) {
                    let (from_chat_id, target_chat_id, messages) = data;
                    window.navigate_to_chat_with_forward(target_chat_id, from_chat_id, messages);
                }
            }
        });
        self.add_action(&navigate_forward_action);
    }

    /// Navigates to a chat and starts forwarding messages.
    fn navigate_to_chat_with_forward(&self, target_chat_id: i64, from_chat_id: i64, messages: Vec<(i64, String)>) {
        let imp = self.imp();

        // Check if we're already in the target chat
        let current_chat_id = imp.current_chat.borrow().as_ref().map(|c| c.id);
        if current_chat_id == Some(target_chat_id) {
            // Already in target chat - directly start forward
            if let Some(chat_view) = imp.chat_view.borrow().as_ref() {
                chat_view.start_forward(from_chat_id, messages);
            }
            return;
        }

        // Store pending forward for when chat loads
        *imp.pending_forward.borrow_mut() = Some((from_chat_id, messages));

        // Find and select the chat row
        if let Some(chat_list) = imp.chat_list.borrow().as_ref() {
            let mut idx = 0;
            while let Some(row) = chat_list.row_at_index(idx) {
                if let Some(chat_row) = row.downcast_ref::<ChatRow>() {
                    if chat_row.chat_id() == target_chat_id {
                        chat_list.select_row(Some(&row));
                        break;
                    }
                }
                idx += 1;
            }
        }
    }
}
