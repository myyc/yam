use adw::prelude::*;
use adw::subclass::prelude::*;

use crate::telegram::TelegramService;
use super::ChatView;

impl ChatView {
    /// Checks if the text ends with an emoji query like :smile and triggers search.
    pub(super) fn check_emoji_query(&self, text: &str, service: &TelegramService) {
        let imp = self.imp();

        // Look for :word pattern at the end of text
        if let Some(colon_pos) = text.rfind(':') {
            let query = &text[colon_pos + 1..];

            // Must be at least 2 characters and only letters/underscores
            if query.len() >= 2 && query.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                // Store the query so we know what to replace
                *imp.emoji_query.borrow_mut() = format!(":{}", query);
                service.search_emojis(query);
                return;
            }
        }

        // No valid query, hide popover
        if let Some(popover) = imp.emoji_suggest_popover.borrow().as_ref() {
            popover.popdown();
        }
        imp.emoji_query.borrow_mut().clear();
    }

    /// Shows emoji suggestions in the popover.
    pub(super) fn show_emoji_suggestions(&self, emojis: &[String]) {
        let imp = self.imp();

        let popover = match imp.emoji_suggest_popover.borrow().as_ref() {
            Some(p) => p.clone(),
            None => return,
        };

        let emoji_box = match imp.emoji_suggest_box.borrow().as_ref() {
            Some(b) => b.clone(),
            None => return,
        };

        // Clear previous suggestions
        while let Some(child) = emoji_box.first_child() {
            emoji_box.remove(&child);
        }

        if emojis.is_empty() || imp.emoji_query.borrow().is_empty() {
            popover.popdown();
            return;
        }

        // Add emoji buttons (limit to 8)
        for emoji in emojis.iter().take(8) {
            let btn = gtk::Button::new();
            btn.set_label(emoji);
            btn.add_css_class("flat");
            btn.add_css_class("circular");
            btn.set_tooltip_text(Some(emoji));

            let emoji_clone = emoji.clone();
            let view_weak = self.downgrade();
            btn.connect_clicked(move |_| {
                if let Some(view) = view_weak.upgrade() {
                    view.insert_emoji(&emoji_clone);
                }
            });

            emoji_box.append(&btn);
        }

        popover.popup();
    }

    /// Inserts an emoji by replacing the :query with the actual emoji.
    pub(super) fn insert_emoji(&self, emoji: &str) {
        let imp = self.imp();

        let entry = match imp.entry.borrow().as_ref() {
            Some(e) => e.clone(),
            None => return,
        };

        let query = imp.emoji_query.borrow().clone();
        if query.is_empty() {
            return;
        }

        let buffer = entry.buffer();
        let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false).to_string();
        if let Some(pos) = text.rfind(&query) {
            // Replace :query with emoji
            let new_text = format!("{}{}", &text[..pos], emoji);
            buffer.set_text(&new_text);
            // Move cursor to end
            let end_iter = buffer.end_iter();
            buffer.place_cursor(&end_iter);
        }

        // Hide popover and clear query
        if let Some(popover) = imp.emoji_suggest_popover.borrow().as_ref() {
            popover.popdown();
        }
        imp.emoji_query.borrow_mut().clear();
    }
}
