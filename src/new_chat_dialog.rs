use adw::prelude::*;
use std::rc::Rc;

use crate::telegram::{TelegramService, User};

pub fn show_new_chat_dialog(parent: &impl IsA<gtk::Widget>, service: Option<Rc<TelegramService>>) {
    let dialog = adw::Window::new();
    dialog.set_title(Some("New Chat"));
    dialog.set_default_size(400, 500);
    dialog.set_modal(true);

    if let Some(root) = parent.root() {
        if let Some(window) = root.downcast_ref::<gtk::Window>() {
            dialog.set_transient_for(Some(window));
        }
    }

    let nav_view = adw::NavigationView::new();

    // Main page - choose type
    let main_page = build_main_page(&nav_view, &dialog, service.clone());
    nav_view.add(&main_page);

    dialog.set_content(Some(&nav_view));

    // Load contacts if service available
    if let Some(ref svc) = service {
        svc.load_contacts();
    }

    dialog.present();
}

fn build_main_page(
    nav_view: &adw::NavigationView,
    dialog: &adw::Window,
    service: Option<Rc<TelegramService>>,
) -> adw::NavigationPage {
    let toolbar_view = adw::ToolbarView::new();

    let header = adw::HeaderBar::new();
    toolbar_view.add_top_bar(&header);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);

    // Search
    let search = gtk::SearchEntry::new();
    search.set_placeholder_text(Some("Search contacts..."));
    search.set_margin_start(12);
    search.set_margin_end(12);
    search.set_margin_top(12);
    search.set_margin_bottom(12);
    content.append(&search);

    // Actions group
    let actions_group = adw::PreferencesGroup::new();
    actions_group.set_margin_start(12);
    actions_group.set_margin_end(12);

    let new_group_row = adw::ActionRow::new();
    new_group_row.set_title("New Group");
    new_group_row.set_subtitle("Create a group chat");
    new_group_row.add_prefix(&gtk::Image::from_icon_name("system-users-symbolic"));
    new_group_row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
    new_group_row.set_activatable(true);
    let nav_view_clone = nav_view.clone();
    let service_clone = service.clone();
    new_group_row.connect_activated(move |_| {
        let page = build_new_group_page(service_clone.clone());
        nav_view_clone.push(&page);
    });
    actions_group.add(&new_group_row);

    let new_channel_row = adw::ActionRow::new();
    new_channel_row.set_title("New Channel");
    new_channel_row.set_subtitle("Create a broadcast channel");
    new_channel_row.add_prefix(&gtk::Image::from_icon_name("audio-speakers-symbolic"));
    new_channel_row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
    new_channel_row.set_activatable(true);
    actions_group.add(&new_channel_row);

    content.append(&actions_group);

    // Contacts list using ListBox for easy management
    let contacts_group = adw::PreferencesGroup::new();
    contacts_group.set_title("Contacts");
    contacts_group.set_margin_start(12);
    contacts_group.set_margin_end(12);
    contacts_group.set_margin_top(12);

    let contacts_list = gtk::ListBox::new();
    contacts_list.set_selection_mode(gtk::SelectionMode::None);
    contacts_list.add_css_class("boxed-list");
    contacts_group.add(&contacts_list);

    // Initially show cached contacts if available
    if let Some(ref svc) = service {
        let cached = svc.get_cached_contacts();
        if !cached.is_empty() {
            populate_contacts_list(&contacts_list, &cached, dialog, service.clone());
        }
    }

    // Listen for contacts update
    if let Some(ref svc) = service {
        let contacts_list_clone = contacts_list.clone();
        let dialog_clone = dialog.clone();
        let service_clone = service.clone();
        svc.connect_contacts_loaded(Box::new(move |contacts| {
            // Clear existing rows
            while let Some(child) = contacts_list_clone.first_child() {
                contacts_list_clone.remove(&child);
            }
            populate_contacts_list(&contacts_list_clone, &contacts, &dialog_clone, service_clone.clone());
        }));
    }

    content.append(&contacts_group);

    // Search filtering
    let contacts_list_filter = contacts_list.clone();
    search.connect_search_changed(move |entry| {
        let text = entry.text().to_lowercase();
        contacts_list_filter.set_filter_func(move |row| {
            if text.is_empty() {
                return true;
            }
            row.widget_name().to_lowercase().contains(&text)
        });
    });

    let scrolled = gtk::ScrolledWindow::new();
    scrolled.set_child(Some(&content));
    scrolled.set_vexpand(true);

    toolbar_view.set_content(Some(&scrolled));

    adw::NavigationPage::builder()
        .title("New Chat")
        .child(&toolbar_view)
        .build()
}

fn populate_contacts_list(
    list: &gtk::ListBox,
    contacts: &[User],
    dialog: &adw::Window,
    service: Option<Rc<TelegramService>>,
) {
    for user in contacts {
        let row = adw::ActionRow::new();
        row.set_title(&user.display_name());
        row.set_widget_name(&user.display_name()); // For filtering
        if let Some(ref username) = user.username {
            row.set_subtitle(&format!("@{}", username));
        }
        let avatar = adw::Avatar::new(40, Some(&user.display_name()), true);
        row.add_prefix(&avatar);
        row.set_activatable(true);

        let dialog_ref = dialog.clone();
        let user_id = user.id;
        let service_clone = service.clone();
        row.connect_activated(move |_| {
            // Create private chat with this user
            if let Some(ref svc) = service_clone {
                svc.create_private_chat(user_id);
            }
            dialog_ref.close();
        });

        list.append(&row);
    }
}

fn build_new_group_page(service: Option<Rc<TelegramService>>) -> adw::NavigationPage {
    let toolbar_view = adw::ToolbarView::new();

    let header = adw::HeaderBar::new();
    toolbar_view.add_top_bar(&header);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);

    // Group info section
    let info_box = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    info_box.set_margin_start(16);
    info_box.set_margin_end(16);
    info_box.set_margin_top(16);
    info_box.set_margin_bottom(16);

    let avatar_button = gtk::Button::new();
    avatar_button.add_css_class("circular");
    avatar_button.set_size_request(72, 72);
    let avatar_content = gtk::Box::new(gtk::Orientation::Vertical, 4);
    avatar_content.set_valign(gtk::Align::Center);
    let camera_icon = gtk::Image::from_icon_name("camera-photo-symbolic");
    camera_icon.set_pixel_size(24);
    avatar_content.append(&camera_icon);
    let add_label = gtk::Label::new(Some("Add"));
    add_label.add_css_class("caption");
    avatar_content.append(&add_label);
    avatar_button.set_child(Some(&avatar_content));
    info_box.append(&avatar_button);

    let name_entry = gtk::Entry::new();
    name_entry.set_placeholder_text(Some("Group Name"));
    name_entry.set_hexpand(true);
    name_entry.set_valign(gtk::Align::Center);
    info_box.append(&name_entry);

    content.append(&info_box);

    // Members section
    let members_label = gtk::Label::new(Some("Add Members"));
    members_label.set_halign(gtk::Align::Start);
    members_label.set_margin_start(16);
    members_label.set_margin_top(8);
    members_label.add_css_class("heading");
    content.append(&members_label);

    // Search
    let search = gtk::SearchEntry::new();
    search.set_placeholder_text(Some("Search contacts..."));
    search.set_margin_start(12);
    search.set_margin_end(12);
    search.set_margin_top(8);
    search.set_margin_bottom(8);
    content.append(&search);

    // Contacts with checkboxes
    let contacts_group = adw::PreferencesGroup::new();
    contacts_group.set_margin_start(12);
    contacts_group.set_margin_end(12);

    if let Some(ref svc) = service {
        let contacts = svc.get_cached_contacts();
        for user in contacts {
            let row = adw::ActionRow::new();
            row.set_title(&user.display_name());
            if let Some(ref username) = user.username {
                row.set_subtitle(&format!("@{}", username));
            }
            let avatar = adw::Avatar::new(40, Some(&user.display_name()), true);
            row.add_prefix(&avatar);

            let check = gtk::CheckButton::new();
            check.set_valign(gtk::Align::Center);
            row.add_suffix(&check);
            row.set_activatable_widget(Some(&check));

            contacts_group.add(&row);
        }
    }

    content.append(&contacts_group);

    // Create button
    let create_button = gtk::Button::with_label("Create Group");
    create_button.add_css_class("suggested-action");
    create_button.add_css_class("pill");
    create_button.set_margin_start(16);
    create_button.set_margin_end(16);
    create_button.set_margin_top(16);
    create_button.set_margin_bottom(16);
    create_button.set_halign(gtk::Align::Center);
    content.append(&create_button);

    let scrolled = gtk::ScrolledWindow::new();
    scrolled.set_child(Some(&content));
    scrolled.set_vexpand(true);

    toolbar_view.set_content(Some(&scrolled));

    adw::NavigationPage::builder()
        .title("New Group")
        .child(&toolbar_view)
        .build()
}
