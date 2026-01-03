use adw::prelude::*;
use gtk::gio;

/// Context for showing the message menu.
pub struct MenuContext {
    pub is_outgoing: bool,
    pub message_id: i64,
    pub message_text: String,
    pub can_delete: bool,
}

/// Shows the message context menu at the given position.
/// The menu uses native GNOME gio::Menu for proper styling.
pub fn show_message_menu(parent: &gtk::Box, x: f64, y: f64, ctx: MenuContext) {
    let menu = gio::Menu::new();

    // Message operations section
    let msg_section = gio::Menu::new();

    let reply_item = gio::MenuItem::new(Some("Reply"), None);
    reply_item.set_action_and_target_value(Some("chat.reply-to-message"), Some(&ctx.message_id.to_variant()));
    msg_section.append_item(&reply_item);

    let forward_item = gio::MenuItem::new(Some("Forward"), None);
    forward_item.set_action_and_target_value(Some("chat.forward"), Some(&ctx.message_id.to_variant()));
    msg_section.append_item(&forward_item);

    let select_item = gio::MenuItem::new(Some("Select"), None);
    select_item.set_action_and_target_value(Some("chat.select"), Some(&ctx.message_id.to_variant()));
    msg_section.append_item(&select_item);

    if ctx.is_outgoing {
        let edit_item = gio::MenuItem::new(Some("Edit"), None);
        edit_item.set_action_and_target_value(Some("chat.edit"), Some(&ctx.message_id.to_variant()));
        msg_section.append_item(&edit_item);
    }
    menu.append_section(None, &msg_section);

    // Copy section
    let copy_section = gio::Menu::new();
    let copy_item = gio::MenuItem::new(Some("Copy Text"), None);
    copy_item.set_action_and_target_value(Some("chat.copy-text"), Some(&ctx.message_text.to_variant()));
    copy_section.append_item(&copy_item);
    menu.append_section(None, &copy_section);

    // Destructive section (only show if user can delete)
    if ctx.can_delete {
        let delete_section = gio::Menu::new();
        let delete_item = gio::MenuItem::new(Some("Delete"), None);
        delete_item.set_action_and_target_value(Some("chat.delete"), Some(&ctx.message_id.to_variant()));
        delete_section.append_item(&delete_item);
        menu.append_section(None, &delete_section);
    }

    let popover = gtk::PopoverMenu::from_model(Some(&menu));
    popover.set_parent(parent);
    popover.set_has_arrow(true);
    popover.set_pointing_to(Some(&gtk::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));

    popover.popup();
}
