use adw::prelude::*;
use adw::subclass::prelude::*;
use gtk::glib;

use super::ChatView;

impl ChatView {
    /// Loads more message history when scrolling up.
    pub(super) fn load_more_history(&self) {
        let imp = self.imp();

        // Don't load if already loading
        if *imp.is_loading_history.borrow() {
            return;
        }

        let oldest_id = *imp.oldest_message_id.borrow();
        if oldest_id == 0 {
            return; // No messages yet
        }

        let chat_id = *imp.current_chat_id.borrow();
        if chat_id == 0 {
            return;
        }

        if let Some(service) = imp.service.borrow().as_ref() {
            *imp.is_loading_history.borrow_mut() = true;
            service.get_chat_history(chat_id, oldest_id, 50);
        }
    }

    /// Scrolls to a message with the given ID.
    pub(super) fn scroll_to_message(&self, message_id: i64) {
        let imp = self.imp();

        let scrolled = match imp.scrolled_window.borrow().as_ref() {
            Some(s) => s.clone(),
            None => return,
        };

        let message_list = match imp.message_list.borrow().as_ref() {
            Some(ml) => ml.clone(),
            None => return,
        };

        // Find the message row with this ID
        let mut child = message_list.first_child();
        while let Some(widget) = child {
            let msg_id: Option<i64> = unsafe {
                widget.data::<i64>("message_id").map(|p| *p.as_ref())
            };
            if msg_id == Some(message_id) {
                // Get widget position relative to the scrolled window
                if let Some(bounds) = widget.compute_bounds(&message_list) {
                    let adj = scrolled.vadjustment();
                    // Scroll to put the message in view (with some padding from top)
                    let target_y = bounds.y() as f64 - 50.0;
                    adj.set_value(target_y.max(0.0));
                }

                // Highlight briefly
                widget.add_css_class("highlighted");
                let widget_clone = widget.clone();
                glib::timeout_add_local_once(std::time::Duration::from_millis(2000), move || {
                    widget_clone.remove_css_class("highlighted");
                });
                return;
            }
            child = widget.next_sibling();
        }
    }

    /// Shows user info for the given user ID.
    pub(super) fn show_user_info(&self, user_id: i64) {
        let imp = self.imp();

        if let Some(service) = imp.service.borrow().as_ref() {
            crate::chat_info_dialog::show_user_info(self, user_id, service);
        }
    }
}
