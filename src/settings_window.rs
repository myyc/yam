use adw::prelude::*;
use std::rc::Rc;

use crate::telegram::TelegramService;

pub fn show_settings(parent: &impl IsA<gtk::Widget>, service: Option<Rc<TelegramService>>) {
    let dialog = adw::PreferencesWindow::new();
    dialog.set_title(Some("Settings"));
    dialog.set_default_size(600, 700);
    dialog.set_modal(true);

    if let Some(root) = parent.root() {
        if let Some(window) = root.downcast_ref::<gtk::Window>() {
            dialog.set_transient_for(Some(window));
        }
    }

    // Load current user data
    if let Some(ref svc) = service {
        svc.load_me();
    }

    // === Account Page ===
    let account_page = adw::PreferencesPage::new();
    account_page.set_title("Account");
    account_page.set_icon_name(Some("user-info-symbolic"));

    // Profile group
    let profile_group = adw::PreferencesGroup::new();
    profile_group.set_title("Profile");

    // Profile header with avatar
    let profile_box = gtk::Box::new(gtk::Orientation::Vertical, 12);
    profile_box.set_margin_top(12);
    profile_box.set_margin_bottom(12);

    // Get user info if available
    let (name, username, phone) = if let Some(ref svc) = service {
        if let Some(user) = svc.get_current_user() {
            (
                user.display_name(),
                user.username.map(|u| format!("@{}", u)).unwrap_or_default(),
                user.phone_number.map(|p| format!("+{}", p)).unwrap_or_default(),
            )
        } else {
            ("Loading...".to_string(), String::new(), String::new())
        }
    } else {
        ("Not logged in".to_string(), String::new(), String::new())
    };

    let avatar = adw::Avatar::new(96, Some(&name), true);
    avatar.set_halign(gtk::Align::Center);
    profile_box.append(&avatar);

    let edit_photo_btn = gtk::Button::with_label("Change Photo");
    edit_photo_btn.set_halign(gtk::Align::Center);
    edit_photo_btn.add_css_class("pill");
    profile_box.append(&edit_photo_btn);

    profile_group.add(&profile_box);

    let name_row = adw::ActionRow::new();
    name_row.set_title("Name");
    name_row.set_subtitle(&name);
    profile_group.add(&name_row);

    if !username.is_empty() {
        let username_row = adw::ActionRow::new();
        username_row.set_title("Username");
        username_row.set_subtitle(&username);
        profile_group.add(&username_row);
    }

    if !phone.is_empty() {
        let phone_row = adw::ActionRow::new();
        phone_row.set_title("Phone Number");
        phone_row.set_subtitle(&phone);
        profile_group.add(&phone_row);
    }

    account_page.add(&profile_group);

    // Account actions group
    let account_actions = adw::PreferencesGroup::new();

    let devices_row = adw::ActionRow::new();
    devices_row.set_title("Active Sessions");
    devices_row.add_prefix(&gtk::Image::from_icon_name("computer-symbolic"));
    devices_row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
    devices_row.set_activatable(true);
    account_actions.add(&devices_row);

    let logout_row = adw::ActionRow::new();
    logout_row.set_title("Log Out");
    logout_row.add_prefix(&gtk::Image::from_icon_name("system-log-out-symbolic"));
    logout_row.set_activatable(true);
    logout_row.add_css_class("error");

    // Wire up logout
    let service_clone = service.clone();
    let dialog_clone = dialog.clone();
    logout_row.connect_activated(move |_| {
        // Show confirmation dialog
        let confirm = adw::AlertDialog::new(
            Some("Log Out"),
            Some("Are you sure you want to log out?"),
        );
        confirm.add_response("cancel", "Cancel");
        confirm.add_response("logout", "Log Out");
        confirm.set_response_appearance("logout", adw::ResponseAppearance::Destructive);
        confirm.set_default_response(Some("cancel"));
        confirm.set_close_response("cancel");

        let svc = service_clone.clone();
        let dlg = dialog_clone.clone();
        confirm.connect_response(None, move |_, response| {
            if response == "logout" {
                if let Some(ref s) = svc {
                    s.log_out();
                }
                dlg.close();
                // The app should handle the auth state change
            }
        });

        confirm.present(Some(&dialog_clone));
    });
    account_actions.add(&logout_row);

    account_page.add(&account_actions);

    dialog.add(&account_page);

    // === Appearance Page ===
    let appearance_page = adw::PreferencesPage::new();
    appearance_page.set_title("Appearance");
    appearance_page.set_icon_name(Some("applications-graphics-symbolic"));

    let theme_group = adw::PreferencesGroup::new();
    theme_group.set_title("Theme");

    let style_row = adw::ComboRow::new();
    style_row.set_title("Color Scheme");
    style_row.set_subtitle("Choose light, dark, or follow system");
    let style_list = gtk::StringList::new(&["System", "Light", "Dark"]);
    style_row.set_model(Some(&style_list));

    // Get current color scheme
    let style_manager = adw::StyleManager::default();
    let current = match style_manager.color_scheme() {
        adw::ColorScheme::ForceLight => 1,
        adw::ColorScheme::PreferDark | adw::ColorScheme::ForceDark => 2,
        _ => 0, // Default/System
    };
    style_row.set_selected(current);

    // Connect to change theme
    style_row.connect_selected_notify(move |row| {
        let scheme = match row.selected() {
            0 => adw::ColorScheme::Default,
            1 => adw::ColorScheme::ForceLight,
            2 => adw::ColorScheme::ForceDark,
            _ => adw::ColorScheme::Default,
        };
        adw::StyleManager::default().set_color_scheme(scheme);
    });
    theme_group.add(&style_row);

    appearance_page.add(&theme_group);

    dialog.add(&appearance_page);

    // === Notifications Page ===
    let notif_page = adw::PreferencesPage::new();
    notif_page.set_title("Notifications");
    notif_page.set_icon_name(Some("preferences-system-notifications-symbolic"));

    let notif_group = adw::PreferencesGroup::new();
    notif_group.set_title("Messages");

    let notif_enabled = adw::SwitchRow::new();
    notif_enabled.set_title("Notifications");
    notif_enabled.set_subtitle("Show notifications for new messages");
    notif_enabled.set_active(true);
    notif_group.add(&notif_enabled);

    let sound_row = adw::SwitchRow::new();
    sound_row.set_title("Sound");
    sound_row.set_subtitle("Play sound for notifications");
    sound_row.set_active(true);
    notif_group.add(&sound_row);

    notif_page.add(&notif_group);

    dialog.add(&notif_page);

    // === About Page ===
    let about_page = adw::PreferencesPage::new();
    about_page.set_title("About");
    about_page.set_icon_name(Some("help-about-symbolic"));

    let about_group = adw::PreferencesGroup::new();

    let version_row = adw::ActionRow::new();
    version_row.set_title("Yam");
    version_row.set_subtitle("Version 0.1.0");
    about_group.add(&version_row);

    let tech_row = adw::ActionRow::new();
    tech_row.set_title("Built with");
    tech_row.set_subtitle("Rust, GTK4, Libadwaita, TDLib");
    about_group.add(&tech_row);

    about_page.add(&about_group);

    dialog.add(&about_page);

    dialog.present();
}
