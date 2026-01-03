use adw::prelude::*;
use adw::subclass::prelude::*;
use gtk::glib;

use crate::message_row::{GroupPosition, MessageRow};
use crate::telegram::{MediaFile, MediaItem, Message, MessageContent, MessageStatus};
use super::album::create_album_mosaic;
use super::helpers::{compute_group_position, create_date_separator, should_show_date_separator};
use super::ChatView;

/// Represents a single item to render (message, album, or separator).
enum RenderItem {
    Message {
        msg: Message,
        is_group: bool,
        group_pos: GroupPosition,
    },
    Album {
        messages: Vec<Message>,
        is_group: bool,
    },
    DateSeparator {
        timestamp: i64,
    },
}

impl ChatView {
    /// Adds messages to the accumulated store and re-renders.
    pub(super) fn add_messages(&self, messages: Vec<Message>) {
        let imp = self.imp();
        let count_before = imp.messages.borrow().len();
        let was_loading_history = *imp.is_loading_history.borrow();

        // Collect file IDs to download
        let mut files_to_download: Vec<i32> = Vec::new();

        // Accumulate messages by ID (no duplicates)
        {
            let mut stored = imp.messages.borrow_mut();
            for msg in messages {
                // If this message replaces a temp message, remove the old one
                if let Some(old_id) = msg.replaces_message_id {
                    stored.remove(&old_id);
                }

                // Collect files that need downloading
                Self::collect_files_to_download(&msg.content, &mut files_to_download);

                stored.insert(msg.id, msg);
            }
        }

        // Trigger downloads for files that aren't downloaded yet
        if let Some(service) = imp.service.borrow().as_ref() {
            for file_id in files_to_download {
                service.download_file(file_id, 5);
            }
        }

        let count_after = imp.messages.borrow().len();

        // Re-render the message list
        self.render_messages_internal(was_loading_history);

        // Handle end of history detection
        if was_loading_history && count_after == count_before {
            // No new messages were added - we've reached the beginning
            // Set oldest_message_id to 0 to stop further load attempts
            *imp.oldest_message_id.borrow_mut() = 0;
        }

        // Reset loading flag
        *imp.is_loading_history.borrow_mut() = false;

        // Auto-fetch more if we got too few messages on initial load
        // (TDLib sometimes returns only 1 cached message on first request)
        let oldest_id = *imp.oldest_message_id.borrow();
        if !was_loading_history && count_after < 10 && oldest_id != 0 {
            self.load_more_history();
        }
    }

    /// Collects file IDs that need to be downloaded from message content.
    pub(super) fn collect_files_to_download(content: &MessageContent, files: &mut Vec<i32>) {
        fn add_if_needed(file: &Option<MediaFile>, files: &mut Vec<i32>, _label: &str) {
            if let Some(f) = file {
                if !f.is_downloaded && f.id != 0 {
                    files.push(f.id);
                }
            }
        }

        match content {
            MessageContent::Photo { thumbnail, photo, .. } => {
                add_if_needed(thumbnail, files, "photo_thumb");
                add_if_needed(photo, files, "photo_full");
            }
            MessageContent::Video { thumbnail, video, .. } => {
                add_if_needed(thumbnail, files, "video_thumb");
                add_if_needed(video, files, "video_full");
            }
            MessageContent::Sticker { thumbnail, sticker, .. } => {
                add_if_needed(thumbnail, files, "sticker_thumb");
                add_if_needed(sticker, files, "sticker_full");
            }
            MessageContent::Animation { thumbnail, .. } => {
                add_if_needed(thumbnail, files, "animation_thumb");
            }
            MessageContent::Document { thumbnail, .. } => {
                add_if_needed(thumbnail, files, "document_thumb");
            }
            _ => {}
        }
    }

    /// Updates the local_path for a file in all stored messages.
    pub(super) fn update_file_in_messages(&self, file_id: i32, local_path: &str) {
        let imp = self.imp();
        let mut stored = imp.messages.borrow_mut();

        for msg in stored.values_mut() {
            Self::update_file_in_content(&mut msg.content, file_id, local_path);
        }
    }

    /// Helper to update a file's local_path in message content. Returns true if updated.
    fn update_file_in_content(content: &mut MessageContent, file_id: i32, local_path: &str) -> bool {
        fn update_file(file: &mut Option<MediaFile>, file_id: i32, local_path: &str) -> bool {
            if let Some(f) = file {
                if f.id == file_id {
                    f.local_path = Some(local_path.to_string());
                    f.is_downloaded = true;
                    return true;
                }
            }
            false
        }

        match content {
            MessageContent::Photo { thumbnail, photo, .. } => {
                update_file(thumbnail, file_id, local_path) | update_file(photo, file_id, local_path)
            }
            MessageContent::Video { thumbnail, video, .. } => {
                update_file(thumbnail, file_id, local_path) | update_file(video, file_id, local_path)
            }
            MessageContent::Sticker { thumbnail, sticker, .. } => {
                update_file(thumbnail, file_id, local_path) | update_file(sticker, file_id, local_path)
            }
            MessageContent::Animation { thumbnail, animation, .. } => {
                update_file(thumbnail, file_id, local_path) | update_file(animation, file_id, local_path)
            }
            MessageContent::Document { thumbnail, file, .. } => {
                update_file(thumbnail, file_id, local_path) | update_file(file, file_id, local_path)
            }
            _ => false,
        }
    }

    /// Marks outgoing messages as read up to the given message ID.
    pub(super) fn mark_messages_read(&self, last_read_id: i64) {
        let imp = self.imp();
        let mut updated = false;

        // Update the stored last_read_outbox_message_id
        let current = *imp.last_read_outbox_message_id.borrow();
        if last_read_id > current {
            *imp.last_read_outbox_message_id.borrow_mut() = last_read_id;
        }

        {
            let mut stored = imp.messages.borrow_mut();
            for msg in stored.values_mut() {
                if msg.is_outgoing && msg.id <= last_read_id && msg.status != MessageStatus::Read {
                    msg.status = MessageStatus::Read;
                    updated = true;
                }
            }
        }

        if updated {
            self.render_messages();
        }
    }

    /// Handles deleted messages from TDLib.
    pub(super) fn handle_messages_deleted(&self, chat_id: i64, message_ids: Vec<i64>) {
        let imp = self.imp();
        let current_chat_id = *imp.current_chat_id.borrow();

        if chat_id == current_chat_id {
            // Remove from current view's message store
            let mut removed = false;
            {
                let mut stored = imp.messages.borrow_mut();
                for msg_id in &message_ids {
                    if stored.remove(msg_id).is_some() {
                        removed = true;
                    }
                }
            }

            // Also remove from selection if in selection mode
            {
                let mut selected = imp.selected_messages.borrow_mut();
                for msg_id in &message_ids {
                    selected.remove(msg_id);
                }
            }

            // Re-render if any messages were removed
            if removed {
                self.render_messages();
            }
        } else {
            // Remove from cached chat if it exists
            let mut cache = imp.chat_cache.borrow_mut();
            if let Some(entry) = cache.get_mut(&chat_id) {
                for msg_id in &message_ids {
                    entry.messages.remove(msg_id);
                }
            }
        }
    }

    /// Handles message content updates (edits) from TDLib.
    pub(super) fn handle_message_content_update(&self, chat_id: i64, message_id: i64, new_content: MessageContent) {
        let imp = self.imp();
        let current_chat_id = *imp.current_chat_id.borrow();

        if chat_id == current_chat_id {
            // Update in current view's message store
            let mut updated = false;
            {
                let mut stored = imp.messages.borrow_mut();
                if let Some(msg) = stored.get_mut(&message_id) {
                    msg.content = new_content;
                    msg.is_edited = true;
                    updated = true;
                }
            }

            // Re-render if message was updated
            if updated {
                self.render_messages();
            }
        } else {
            // Update in cached chat if it exists
            let mut cache = imp.chat_cache.borrow_mut();
            if let Some(entry) = cache.get_mut(&chat_id) {
                if let Some(msg) = entry.messages.get_mut(&message_id) {
                    msg.content = new_content;
                    msg.is_edited = true;
                }
            }
        }
    }

    /// Renders messages from the accumulated store to the UI.
    pub(super) fn render_messages(&self) {
        self.render_messages_internal(false);
    }

    /// Internal render with scroll position preservation option.
    fn render_messages_internal(&self, preserve_scroll: bool) {
        let imp = self.imp();
        let message_list = match imp.message_list.borrow().as_ref() {
            Some(ml) => ml.clone(),
            None => return,
        };
        let is_group = *imp.is_group.borrow();

        // Get scroll position before render if we need to preserve it
        let scroll_info = if preserve_scroll {
            imp.scrolled_window.borrow().as_ref().map(|sw| {
                let adj = sw.vadjustment();
                (adj.upper(), adj.value())
            })
        } else {
            None
        };

        // Clear UI
        while let Some(child) = message_list.first_child() {
            message_list.remove(&child);
        }

        // Get messages sorted by date, keeping album messages contiguous
        let mut messages: Vec<_> = imp.messages.borrow().values().cloned().collect();
        messages.sort_by_key(|m| (m.date, m.media_album_id.unwrap_or(i64::MAX), m.id));

        // Update read status for outgoing messages based on last_read_outbox_message_id
        let last_read_id = *imp.last_read_outbox_message_id.borrow();
        for msg in &mut messages {
            if msg.is_outgoing && msg.id <= last_read_id && msg.status == crate::telegram::MessageStatus::Sent {
                msg.status = crate::telegram::MessageStatus::Read;
            }
        }

        // Track oldest message for infinite scrolling
        if let Some(oldest) = messages.first() {
            *imp.oldest_message_id.borrow_mut() = oldest.id;
        }

        // Prepare render items (handle albums by grouping)
        let render_items = Self::prepare_render_items(&messages, is_group);
        let mut files_to_download: Vec<i32> = Vec::new();

        // Get delete permission context
        let is_saved_messages = *imp.is_saved_messages.borrow();
        let is_channel = *imp.is_channel.borrow();

        // Render all items
        for item in &render_items {
            Self::render_item(
                &message_list,
                item,
                &mut files_to_download,
                is_saved_messages,
                is_channel,
            );
        }

        // Trigger downloads for first batch
        if !files_to_download.is_empty() {
            if let Some(service) = imp.service.borrow().as_ref() {
                for file_id in files_to_download {
                    service.download_file(file_id, 10);
                }
            }
        }

        // Handle scroll position
        // Note: Each chat has its own ScrolledWindow now, so adjustments are isolated
        if let Some(scrolled) = imp.scrolled_window.borrow().as_ref() {
            let adj = scrolled.vadjustment();

            if let Some((old_upper, old_value)) = scroll_info {
                // Preserve scroll position when loading history
                glib::idle_add_local_once(move || {
                    let new_upper = adj.upper();
                    let height_added = new_upper - old_upper;
                    adj.set_value(old_value + height_added);
                });
            } else {
                // Scroll to bottom for new messages
                glib::idle_add_local_once(move || {
                    adj.set_value(adj.upper());
                });
            }
        }

        // Mark incoming messages as viewed (read receipts)
        let chat_id = *imp.current_chat_id.borrow();
        if chat_id != 0 {
            let message_ids: Vec<i64> = messages
                .iter()
                .filter(|m| !m.is_outgoing)
                .map(|m| m.id)
                .collect();

            if !message_ids.is_empty() {
                if let Some(service) = imp.service.borrow().as_ref() {
                    service.view_messages(chat_id, &message_ids);
                }
            }
        }

        // Rebuild media index for navigation
        self.rebuild_media_index(&messages);
    }

    /// Rebuilds the media index from current messages for MediaViewer navigation.
    fn rebuild_media_index(&self, messages: &[Message]) {
        let items: Vec<MediaItem> = messages
            .iter()
            .filter_map(|msg| match &msg.content {
                MessageContent::Photo { thumbnail, photo, width, height, caption } => {
                    Some(MediaItem::Photo {
                        message_id: msg.id,
                        thumbnail: thumbnail.clone(),
                        photo: photo.clone(),
                        width: *width,
                        height: *height,
                        caption: caption.clone(),
                    })
                }
                MessageContent::Video { thumbnail, video, width, height, duration, caption } => {
                    Some(MediaItem::Video {
                        message_id: msg.id,
                        thumbnail: thumbnail.clone(),
                        video: video.clone(),
                        width: *width,
                        height: *height,
                        duration: *duration,
                        caption: caption.clone(),
                    })
                }
                _ => None,
            })
            .collect();

        *self.imp().media_items.borrow_mut() = items;
    }

    /// Prepares render items from messages, handling album grouping.
    fn prepare_render_items(messages: &[Message], is_group: bool) -> Vec<RenderItem> {
        let mut items = Vec::new();
        let mut i = 0;

        while i < messages.len() {
            let msg = &messages[i];

            // Check if this is part of an album
            if let Some(album_id) = msg.media_album_id {
                let mut album_messages = vec![msg.clone()];
                let mut j = i + 1;
                while j < messages.len() {
                    if messages[j].media_album_id == Some(album_id) {
                        album_messages.push(messages[j].clone());
                        j += 1;
                    } else {
                        break;
                    }
                }
                items.push(RenderItem::Album {
                    messages: album_messages,
                    is_group,
                });
                i = j;
            } else {
                // Check for date separator
                let prev_msg = if i > 0 { Some(&messages[i - 1]) } else { None };
                if should_show_date_separator(msg, prev_msg) {
                    items.push(RenderItem::DateSeparator { timestamp: msg.date });
                }

                // Regular message
                let next_msg = messages.get(i + 1);
                let group_pos = compute_group_position(msg, prev_msg, next_msg);
                items.push(RenderItem::Message {
                    msg: msg.clone(),
                    is_group,
                    group_pos,
                });
                i += 1;
            }
        }
        items
    }

    /// Renders a single item to the message list (appends at bottom).
    fn render_item(
        message_list: &gtk::Box,
        item: &RenderItem,
        files_to_download: &mut Vec<i32>,
        is_saved_messages: bool,
        is_channel: bool,
    ) {
        match item {
            RenderItem::Message { msg, is_group, group_pos } => {
                Self::collect_files_to_download(&msg.content, files_to_download);
                // Can delete if: saved messages (always) or own message
                // In channels, only admins can delete others' messages (not tracked yet)
                let can_delete = is_saved_messages || msg.is_outgoing;
                let _ = is_channel; // Reserved for future admin check
                let row = MessageRow::new(msg, *is_group, *group_pos, can_delete);
                unsafe { row.set_data("message_id", msg.id); }
                message_list.append(&row);
            }
            RenderItem::Album { messages, is_group } => {
                for m in messages {
                    Self::collect_files_to_download(&m.content, files_to_download);
                }
                let album_widget = create_album_mosaic(messages, *is_group);
                message_list.append(&album_widget);
            }
            RenderItem::DateSeparator { timestamp } => {
                let separator = create_date_separator(*timestamp);
                message_list.append(&separator);
            }
        }
    }
}
