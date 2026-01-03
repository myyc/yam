use adw::prelude::*;
use std::rc::Rc;

use crate::telegram::TelegramService;

/// Context for delete operation
pub struct DeleteContext {
    pub chat_id: i64,
    pub message_ids: Vec<i64>,
    pub is_saved_messages: bool,
    pub is_private_chat: bool,
    pub is_outgoing: bool,
    pub can_delete_for_everyone: bool,
}

/// Shows a confirmation dialog before deleting messages.
pub fn show_delete_dialog(
    parent: &impl IsA<gtk::Widget>,
    context: DeleteContext,
    service: &Rc<TelegramService>,
    on_complete: impl Fn() + 'static,
) {
    let dialog = adw::AlertDialog::new(
        Some(&format!(
            "Delete {}?",
            if context.message_ids.len() == 1 {
                "message".to_string()
            } else {
                format!("{} messages", context.message_ids.len())
            }
        )),
        None,
    );

    dialog.add_response("cancel", "Cancel");
    dialog.add_response("delete", "Delete");
    dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");

    // Add "delete for everyone" checkbox if applicable
    let revoke_check = if context.can_delete_for_everyone && !context.is_saved_messages {
        let check = gtk::CheckButton::with_label("Also delete for everyone");
        check.set_active(true); // Default to deleting for everyone
        check.set_margin_top(12);
        check.set_halign(gtk::Align::Center);
        dialog.set_extra_child(Some(&check));
        Some(check)
    } else {
        None
    };

    let service_clone = Rc::clone(service);
    let on_complete = Rc::new(std::cell::RefCell::new(Some(Box::new(on_complete) as Box<dyn Fn()>)));

    dialog.connect_response(None, move |_, response| {
        if response == "delete" {
            // Determine revoke value
            let revoke = if context.is_saved_messages {
                // Saved messages: always just delete for self
                false
            } else if let Some(ref check) = revoke_check {
                check.is_active()
            } else {
                // Default: delete for everyone if we can
                context.can_delete_for_everyone
            };

            service_clone.delete_messages(context.chat_id, &context.message_ids, revoke);

            if let Some(callback) = on_complete.borrow_mut().take() {
                callback();
            }
        }
    });

    dialog.present(Some(parent));
}
