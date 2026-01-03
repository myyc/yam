use adw::prelude::*;
use gtk::glib;
use std::rc::Rc;

use crate::telegram::{Chat, ChatKind, TelegramService, User};

/// Shows info dialog - either for a user (by ID) or a chat.
/// For private chats, this shows user info. For groups/channels, shows group info.
pub fn show_user_info(parent: &impl IsA<gtk::Widget>, user_id: i64, service: &Rc<TelegramService>) {
    let user = match service.get_user(user_id) {
        Some(u) => u,
        None => return,
    };

    // Try to find the private chat with this user for additional context (like avatar)
    let chat = service.get_all_chats().into_iter().find(|c| {
        matches!(&c.kind, ChatKind::Private { user_id: uid } if *uid == user_id)
    });

    show_info_dialog(parent, Some(&user), chat.as_ref(), service);
}

/// Shows info for a chat. For private chats, shows user profile.
pub fn show_chat_info(parent: &impl IsA<gtk::Widget>, chat: &Chat, service: Option<Rc<TelegramService>>) {
    let service = match service {
        Some(s) => s,
        None => return,
    };

    // For private chats, get the user and show user info
    let user = if let ChatKind::Private { user_id } = &chat.kind {
        service.get_user(*user_id)
    } else {
        None
    };

    show_info_dialog(parent, user.as_ref(), Some(chat), &service);
}

/// Internal: shows the unified info dialog.
fn show_info_dialog(
    parent: &impl IsA<gtk::Widget>,
    user: Option<&User>,
    chat: Option<&Chat>,
    _service: &Rc<TelegramService>,
) {
    let dialog = adw::Dialog::new();
    dialog.set_content_width(360);
    dialog.set_content_height(480);

    // Determine title and subtitle
    let (title, subtitle, is_group) = if let Some(user) = user {
        let subtitle = user.username.as_ref().map(|u| format!("@{}", u));
        (user.display_name(), subtitle, false)
    } else if let Some(chat) = chat {
        let subtitle = match &chat.kind {
            ChatKind::Group { member_count } => Some(format!("{} members", member_count)),
            ChatKind::Supergroup { member_count, is_channel } => {
                if *is_channel {
                    Some(format!("{} subscribers", member_count))
                } else {
                    Some(format!("{} members", member_count))
                }
            }
            _ => None,
        };
        (chat.title.clone(), subtitle, true)
    } else {
        return;
    };

    dialog.set_title(&title);

    let toolbar_view = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    header.set_show_title(false);
    toolbar_view.add_top_bar(&header);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);

    // Avatar section
    let avatar_box = gtk::Box::new(gtk::Orientation::Vertical, 12);
    avatar_box.set_margin_top(24);
    avatar_box.set_margin_bottom(24);
    avatar_box.set_halign(gtk::Align::Center);

    let avatar = adw::Avatar::new(96, Some(&title), true);

    // Set custom avatar if available from chat
    if let Some(chat) = chat {
        if let Some(ref avatar_file) = chat.avatar {
            if let Some(ref path) = avatar_file.local_path {
                if let Ok(texture) = gtk::gdk::Texture::from_filename(path) {
                    avatar.set_custom_image(Some(&texture));
                }
            }
        }
    }

    avatar_box.append(&avatar);

    let title_label = gtk::Label::new(Some(&title));
    title_label.add_css_class("title-1");
    avatar_box.append(&title_label);

    if let Some(ref sub) = subtitle {
        let subtitle_label = gtk::Label::new(Some(sub));
        subtitle_label.add_css_class("dim-label");
        avatar_box.append(&subtitle_label);
    }

    content.append(&avatar_box);

    // Info section
    let info_group = adw::PreferencesGroup::new();
    info_group.set_margin_start(12);
    info_group.set_margin_end(12);

    // User-specific info
    if let Some(user) = user {
        if let Some(ref username) = user.username {
            let username_row = adw::ActionRow::new();
            username_row.set_title("Username");
            username_row.set_subtitle(&format!("@{}", username));
            username_row.add_prefix(&gtk::Image::from_icon_name("user-info-symbolic"));
            info_group.add(&username_row);
        }

        if let Some(ref phone) = user.phone_number {
            let phone_row = adw::ActionRow::new();
            phone_row.set_title("Phone");
            phone_row.set_subtitle(&format!("+{}", phone));
            phone_row.add_prefix(&gtk::Image::from_icon_name("call-start-symbolic"));
            info_group.add(&phone_row);
        }
    }

    // Notifications toggle (if we have a chat)
    if let Some(chat) = chat {
        let notif_row = adw::SwitchRow::new();
        notif_row.set_title("Notifications");
        notif_row.add_prefix(&gtk::Image::from_icon_name("preferences-system-notifications-symbolic"));
        notif_row.set_active(!chat.is_muted);
        info_group.add(&notif_row);
    }

    content.append(&info_group);

    // Actions section
    let actions_group = adw::PreferencesGroup::new();
    actions_group.set_margin_start(12);
    actions_group.set_margin_end(12);
    actions_group.set_margin_top(12);

    if is_group {
        // Group actions
        let leave_row = adw::ActionRow::new();
        leave_row.set_title("Leave Chat");
        leave_row.add_prefix(&gtk::Image::from_icon_name("system-log-out-symbolic"));
        leave_row.set_activatable(true);
        leave_row.add_css_class("error");
        actions_group.add(&leave_row);
    } else if let Some(user) = user {
        // User actions
        if !user.is_contact {
            let add_contact_row = adw::ActionRow::new();
            add_contact_row.set_title("Add to Contacts");
            add_contact_row.add_prefix(&gtk::Image::from_icon_name("contact-new-symbolic"));
            add_contact_row.set_activatable(true);
            actions_group.add(&add_contact_row);
        }

        let block_row = adw::ActionRow::new();
        block_row.set_title("Block User");
        block_row.add_prefix(&gtk::Image::from_icon_name("action-unavailable-symbolic"));
        block_row.set_activatable(true);
        block_row.add_css_class("error");
        actions_group.add(&block_row);
    }

    content.append(&actions_group);

    let scrolled = gtk::ScrolledWindow::new();
    scrolled.set_child(Some(&content));
    scrolled.set_vexpand(true);

    toolbar_view.set_content(Some(&scrolled));
    dialog.set_child(Some(&toolbar_view));

    // Close on Escape
    let key_controller = gtk::EventControllerKey::new();
    let dialog_clone = dialog.clone();
    key_controller.connect_key_pressed(move |_, key, _, _| {
        if key == gtk::gdk::Key::Escape {
            dialog_clone.close();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    dialog.add_controller(key_controller);

    if let Some(root) = parent.root() {
        if let Some(window) = root.downcast_ref::<gtk::Window>() {
            dialog.present(Some(window));
        }
    }
}
