use adw::prelude::*;
use gtk::glib;
use std::rc::Rc;

use crate::telegram::{Chat, ChatKind, TelegramService};

/// Data for forwarding messages: (from_chat_id, target_chat_id, messages as (id, preview))
pub struct ForwardData {
    pub from_chat_id: i64,
    pub target_chat_id: i64,
    pub messages: Vec<(i64, String)>,
}

/// Shows a dialog to select a chat for forwarding messages.
/// Calls on_select with the forward data when a chat is selected.
pub fn show_forward_dialog(
    parent: &impl IsA<gtk::Widget>,
    from_chat_id: i64,
    messages: Vec<(i64, String)>, // (message_id, preview_text)
    service: &Rc<TelegramService>,
    on_select: impl Fn(ForwardData) + 'static,
) {
    let dialog = adw::Dialog::new();
    let msg_count = messages.len();
    let title = if msg_count == 1 {
        "Forward message".to_string()
    } else {
        format!("Forward {} messages", msg_count)
    };
    dialog.set_title(&title);
    dialog.set_content_width(320);
    dialog.set_content_height(480);

    let toolbar_view = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    toolbar_view.add_top_bar(&header);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);

    // Search entry
    let search_entry = gtk::SearchEntry::new();
    search_entry.set_placeholder_text(Some("Search chats..."));
    search_entry.set_margin_start(12);
    search_entry.set_margin_end(12);
    search_entry.set_margin_top(8);
    search_entry.set_margin_bottom(8);
    content.append(&search_entry);

    // Scrolled list of chats
    let scrolled = gtk::ScrolledWindow::new();
    scrolled.set_vexpand(true);
    scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);

    let list_box = gtk::ListBox::new();
    list_box.set_selection_mode(gtk::SelectionMode::None);
    list_box.add_css_class("boxed-list");
    list_box.set_margin_start(12);
    list_box.set_margin_end(12);
    list_box.set_margin_bottom(12);

    // Get all chats excluding channels and indirect chats
    let mut chats: Vec<Chat> = service.get_all_chats()
        .into_iter()
        .filter(|chat| {
            // Only include chats in main chat list
            chat.is_in_chat_list
            // Exclude channels
            && !matches!(&chat.kind, ChatKind::Supergroup { is_channel: true, .. })
        })
        .collect();

    // Sort by pinned first, then by last message date
    chats.sort_by(|a, b| {
        match (a.is_pinned, b.is_pinned) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => {
                let a_date = a.last_message.as_ref().map(|m| m.date).unwrap_or(0);
                let b_date = b.last_message.as_ref().map(|m| m.date).unwrap_or(0);
                b_date.cmp(&a_date)
            }
        }
    });

    // Wrap on_select in Rc for sharing across closures
    let on_select_ref = Rc::new(std::cell::RefCell::new(Some(Box::new(on_select) as Box<dyn Fn(ForwardData)>)));

    // Create rows for each chat
    for chat in &chats {
        let row = create_chat_row(chat);

        let target_chat_id = chat.id;
        let dialog_clone = dialog.clone();
        let messages_clone = messages.clone();
        let on_select_clone = Rc::clone(&on_select_ref);

        // We need to use a gesture since ListBoxRow doesn't have a simple click handler
        let gesture = gtk::GestureClick::new();
        gesture.connect_released(move |_, _, _, _| {
            dialog_clone.close();

            // Call selection handler with forward data
            if let Some(callback) = on_select_clone.borrow_mut().take() {
                callback(ForwardData {
                    from_chat_id,
                    target_chat_id,
                    messages: messages_clone.clone(),
                });
            }
        });
        row.add_controller(gesture);

        list_box.append(&row);
    }

    // Store chats for filtering
    let chats_for_filter = chats.clone();
    let list_box_clone = list_box.clone();

    // Search filtering
    search_entry.connect_search_changed(move |entry| {
        let query = entry.text().to_lowercase();

        let mut idx = 0;
        while let Some(row) = list_box_clone.row_at_index(idx) {
            if query.is_empty() {
                row.set_visible(true);
            } else if let Some(chat) = chats_for_filter.get(idx as usize) {
                let matches = chat.title.to_lowercase().contains(&query);
                row.set_visible(matches);
            }
            idx += 1;
        }
    });

    scrolled.set_child(Some(&list_box));
    content.append(&scrolled);

    toolbar_view.set_content(Some(&content));
    dialog.set_child(Some(&toolbar_view));

    // Close on Escape (capture phase to intercept before search entry)
    let key_controller = gtk::EventControllerKey::new();
    key_controller.set_propagation_phase(gtk::PropagationPhase::Capture);
    let dialog_clone = dialog.clone();
    key_controller.connect_key_pressed(move |_, key, _, _| {
        if key == gtk::gdk::Key::Escape {
            dialog_clone.close();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    dialog.add_controller(key_controller);

    dialog.present(Some(parent));
}

/// Creates a row for a chat in the forward list.
fn create_chat_row(chat: &Chat) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_activatable(true);
    row.add_css_class("forward-chat-row");

    let hbox = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    hbox.set_margin_start(8);
    hbox.set_margin_end(8);
    hbox.set_margin_top(8);
    hbox.set_margin_bottom(8);

    // Avatar
    let avatar = adw::Avatar::new(40, Some(&chat.title), true);

    // Try to load avatar image
    if let Some(ref media_file) = chat.avatar {
        if let Some(ref path) = media_file.local_path {
            if std::path::Path::new(path).exists() {
                let file = gtk::gio::File::for_path(path);
                let texture = gtk::gdk::Texture::from_file(&file).ok();
                if let Some(tex) = texture {
                    avatar.set_custom_image(Some(&tex));
                }
            }
        }
    }
    hbox.append(&avatar);

    // Title and subtitle
    let vbox = gtk::Box::new(gtk::Orientation::Vertical, 2);
    vbox.set_valign(gtk::Align::Center);
    vbox.set_hexpand(true);

    let title_label = gtk::Label::new(Some(&chat.title));
    title_label.set_halign(gtk::Align::Start);
    title_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    title_label.add_css_class("heading");
    vbox.append(&title_label);

    // Subtitle based on chat type
    let subtitle = match &chat.kind {
        ChatKind::Private { .. } | ChatKind::Secret { .. } => None,
        ChatKind::Group { member_count } => Some(format!("{} members", member_count)),
        ChatKind::Supergroup { member_count, is_channel } => {
            if *is_channel {
                Some(format!("{} subscribers", member_count))
            } else {
                Some(format!("{} members", member_count))
            }
        }
    };

    if let Some(sub) = subtitle {
        let sub_label = gtk::Label::new(Some(&sub));
        sub_label.set_halign(gtk::Align::Start);
        sub_label.add_css_class("dim-label");
        sub_label.add_css_class("caption");
        vbox.append(&sub_label);
    }

    hbox.append(&vbox);
    row.set_child(Some(&hbox));
    row
}
