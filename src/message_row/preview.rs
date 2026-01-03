use adw::prelude::*;
use gtk::glib;

use crate::telegram::{ForwardInfo, ReplyInfo, WebPagePreview};
use super::helpers::scale_dimensions;

/// Creates a forward header showing the original sender.
pub fn create_forward_header(forward_info: &ForwardInfo) -> gtk::Box {
    let forward_box = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    forward_box.add_css_class("forward-header");

    let icon = gtk::Image::from_icon_name("mail-forward-symbolic");
    icon.set_pixel_size(12);
    icon.add_css_class("dim-label");
    forward_box.append(&icon);

    let label = gtk::Label::new(Some(&format!("Forwarded from {}", forward_info.origin_sender_name)));
    label.add_css_class("caption");
    label.add_css_class("dim-label");
    label.set_halign(gtk::Align::Start);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    forward_box.append(&label);

    forward_box
}

/// Creates a reply preview showing the message being replied to.
pub fn create_reply_preview(reply_info: &ReplyInfo) -> gtk::Box {
    let reply_box = gtk::Box::new(gtk::Orientation::Vertical, 2);
    reply_box.add_css_class("reply-preview");
    reply_box.add_css_class("clickable");
    reply_box.set_cursor_from_name(Some("pointer"));

    // Make clickable to scroll to replied message
    let message_id = reply_info.message_id;
    let gesture = gtk::GestureClick::new();
    gesture.connect_released(move |gesture, _, _, _| {
        if let Some(widget) = gesture.widget() {
            widget.activate_action("chat.scroll-to-message", Some(&message_id.to_variant())).ok();
        }
    });
    reply_box.add_controller(gesture);

    // Sender name (or "Reply" if not known)
    let sender_text = if !reply_info.sender_name.is_empty() {
        &reply_info.sender_name
    } else {
        "Reply"
    };
    let sender_label = gtk::Label::new(Some(sender_text));
    sender_label.add_css_class("caption");
    sender_label.add_css_class("accent");
    sender_label.set_halign(gtk::Align::Start);
    sender_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    reply_box.append(&sender_label);

    // Content preview (if available)
    if !reply_info.content_preview.is_empty() {
        let content_label = gtk::Label::new(Some(&reply_info.content_preview));
        content_label.add_css_class("caption");
        content_label.add_css_class("dim-label");
        content_label.set_halign(gtk::Align::Start);
        content_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        content_label.set_max_width_chars(40);
        reply_box.append(&content_label);
    }

    reply_box
}

/// Creates a web page preview with thumbnail, title, and description.
pub fn create_web_page_preview(web_page: &WebPagePreview, is_outgoing: bool) -> gtk::Box {
    let preview_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
    preview_box.add_css_class("web-preview");
    preview_box.add_css_class("clickable");
    if is_outgoing {
        preview_box.add_css_class("outgoing");
    }
    preview_box.set_margin_top(8);
    preview_box.set_cursor_from_name(Some("pointer"));

    // Make the whole preview clickable to open URL
    let url = web_page.url.clone();
    let gesture = gtk::GestureClick::new();
    gesture.connect_released(move |_, _, _, _| {
        let _ = open::that(&url);
    });
    preview_box.add_controller(gesture);

    // Thumbnail image (if available)
    if let Some(ref photo) = web_page.photo {
        if let Some(ref path) = photo.local_path {
            if std::path::Path::new(path).exists() {
                let (w, h) = scale_dimensions(
                    web_page.photo_width,
                    web_page.photo_height,
                    280, 150
                );

                if let Ok(pixbuf) = gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(path, w, h, true) {
                    let texture = gtk::gdk::Texture::for_pixbuf(&pixbuf);
                    let picture = gtk::Picture::for_paintable(&texture);
                    picture.set_can_shrink(false);
                    picture.add_css_class("web-preview-image");
                    preview_box.append(&picture);
                }
            }
        }
    }

    // Site name
    if let Some(ref site_name) = web_page.site_name {
        let site_label = gtk::Label::new(Some(site_name));
        site_label.add_css_class("caption");
        site_label.add_css_class("dim-label");
        site_label.set_halign(gtk::Align::Start);
        preview_box.append(&site_label);
    }

    // Title
    if let Some(ref title) = web_page.title {
        let title_label = gtk::Label::new(Some(title));
        title_label.add_css_class("heading");
        title_label.set_halign(gtk::Align::Start);
        title_label.set_wrap(true);
        title_label.set_max_width_chars(40);
        title_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        title_label.set_lines(2);
        preview_box.append(&title_label);
    }

    // Description
    if let Some(ref description) = web_page.description {
        if !description.is_empty() {
            let desc_label = gtk::Label::new(Some(description));
            desc_label.add_css_class("caption");
            desc_label.set_halign(gtk::Align::Start);
            desc_label.set_wrap(true);
            desc_label.set_max_width_chars(40);
            desc_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            desc_label.set_lines(3);
            preview_box.append(&desc_label);
        }
    }

    preview_box
}
