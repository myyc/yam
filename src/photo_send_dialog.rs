use adw::prelude::*;
use gtk::glib;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

/// Result of the photo send dialog.
pub struct PhotoSendResult {
    pub paths: Vec<PathBuf>,
    pub caption: String,
    pub compress: bool,
}

/// Shows a dialog for sending photos with preview, caption, and options.
pub fn show_photo_send_dialog<F>(
    parent: &impl IsA<gtk::Widget>,
    paths: Vec<PathBuf>,
    on_send: F,
) where
    F: Fn(PhotoSendResult) + 'static,
{
    if paths.is_empty() {
        return;
    }

    let dialog = adw::Dialog::new();
    dialog.set_content_width(400);
    dialog.set_content_height(520);

    let count = paths.len();
    let title = if count == 1 {
        "Send an image".to_string()
    } else {
        format!("Send {} images", count)
    };
    dialog.set_title(&title);

    // State
    let current_index = Rc::new(Cell::new(0usize));
    let paths_state: Rc<RefCell<Vec<PathBuf>>> = Rc::new(RefCell::new(paths));
    let compress = Rc::new(Cell::new(true));

    let toolbar_view = adw::ToolbarView::new();

    // Header bar (simple, just title)
    let header = adw::HeaderBar::new();
    header.set_show_title(true);
    toolbar_view.add_top_bar(&header);

    // Main content
    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_start(16);
    content.set_margin_end(16);
    content.set_margin_top(8);
    content.set_margin_bottom(16);

    // === Image preview area ===
    let preview_frame = gtk::Frame::new(None);
    preview_frame.set_vexpand(true);
    preview_frame.set_halign(gtk::Align::Center);
    preview_frame.add_css_class("photo-preview-frame");

    // Overlay for image + navigation arrows
    let preview_overlay = gtk::Overlay::new();

    let preview_picture = gtk::Picture::new();
    preview_picture.set_content_fit(gtk::ContentFit::Contain);
    preview_picture.set_vexpand(true);
    preview_picture.add_css_class("photo-preview-rounded");
    preview_overlay.set_child(Some(&preview_picture));

    // Navigation arrows (only if multiple images)
    if count > 1 {
        let nav_box = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        nav_box.set_valign(gtk::Align::Center);
        nav_box.set_hexpand(true);

        let prev_button = gtk::Button::from_icon_name("go-previous-symbolic");
        prev_button.add_css_class("circular");
        prev_button.add_css_class("osd");
        prev_button.set_halign(gtk::Align::Start);
        prev_button.set_margin_start(8);

        let next_button = gtk::Button::from_icon_name("go-next-symbolic");
        next_button.add_css_class("circular");
        next_button.add_css_class("osd");
        next_button.set_halign(gtk::Align::End);
        next_button.set_margin_end(8);
        next_button.set_hexpand(true);

        nav_box.append(&prev_button);
        nav_box.append(&next_button);
        preview_overlay.add_overlay(&nav_box);

        // Connect navigation
        {
            let current_index = Rc::clone(&current_index);
            let paths_state = Rc::clone(&paths_state);
            let preview_picture = preview_picture.clone();
            let prev_button_ref = prev_button.clone();
            let next_button_ref = next_button.clone();
            prev_button.connect_clicked(move |_| {
                let idx = current_index.get();
                if idx > 0 {
                    current_index.set(idx - 1);
                    let paths = paths_state.borrow();
                    if let Some(path) = paths.get(idx - 1) {
                        if let Ok(texture) = gtk::gdk::Texture::from_filename(path) {
                            preview_picture.set_paintable(Some(&texture));
                        }
                    }
                    prev_button_ref.set_sensitive(idx - 1 > 0);
                    next_button_ref.set_sensitive(true);
                }
            });
        }

        {
            let current_index = Rc::clone(&current_index);
            let paths_state = Rc::clone(&paths_state);
            let preview_picture = preview_picture.clone();
            let prev_button_ref = prev_button.clone();
            let next_button_ref = next_button.clone();
            next_button.connect_clicked(move |_| {
                let paths = paths_state.borrow();
                let idx = current_index.get();
                if idx < paths.len() - 1 {
                    current_index.set(idx + 1);
                    if let Some(path) = paths.get(idx + 1) {
                        if let Ok(texture) = gtk::gdk::Texture::from_filename(path) {
                            preview_picture.set_paintable(Some(&texture));
                        }
                    }
                    prev_button_ref.set_sensitive(true);
                    next_button_ref.set_sensitive(idx + 1 < paths.len() - 1);
                }
            });
        }

        // Initial state
        prev_button.set_sensitive(false);
        next_button.set_sensitive(count > 1);
    }

    preview_frame.set_child(Some(&preview_overlay));
    content.append(&preview_frame);

    // === Thumbnail strip (only if multiple images) ===
    if count > 1 {
        let thumbnail_scroll = gtk::ScrolledWindow::new();
        thumbnail_scroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Never);
        thumbnail_scroll.set_max_content_width(360);

        let thumbnail_box = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        thumbnail_box.set_halign(gtk::Align::Center);
        thumbnail_box.set_margin_top(4);

        for (i, path) in paths_state.borrow().iter().enumerate() {
            let thumb_frame = gtk::Frame::new(None);
            thumb_frame.add_css_class("photo-thumbnail-frame");
            if i == 0 {
                thumb_frame.add_css_class("selected");
            }

            let thumb_picture = gtk::Picture::new();
            thumb_picture.set_content_fit(gtk::ContentFit::Cover);
            thumb_picture.set_size_request(56, 56);
            thumb_picture.add_css_class("photo-thumbnail-rounded");

            if let Ok(texture) = gtk::gdk::Texture::from_filename(path) {
                thumb_picture.set_paintable(Some(&texture));
            }

            thumb_frame.set_child(Some(&thumb_picture));

            let gesture = gtk::GestureClick::new();
            let current_index = Rc::clone(&current_index);
            let paths_state = Rc::clone(&paths_state);
            let preview_picture = preview_picture.clone();
            let thumbnail_box_ref = thumbnail_box.clone();
            gesture.connect_released(move |_, _, _, _| {
                current_index.set(i);
                let paths = paths_state.borrow();
                if let Some(path) = paths.get(i) {
                    if let Ok(texture) = gtk::gdk::Texture::from_filename(path) {
                        preview_picture.set_paintable(Some(&texture));
                    }
                }
                // Update selection styling
                let mut child = thumbnail_box_ref.first_child();
                let mut idx = 0;
                while let Some(c) = child {
                    if let Some(frame) = c.downcast_ref::<gtk::Frame>() {
                        if idx == i {
                            frame.add_css_class("selected");
                        } else {
                            frame.remove_css_class("selected");
                        }
                    }
                    child = c.next_sibling();
                    idx += 1;
                }
            });
            thumb_frame.add_controller(gesture);

            thumbnail_box.append(&thumb_frame);
        }

        thumbnail_scroll.set_child(Some(&thumbnail_box));
        content.append(&thumbnail_scroll);
    }

    // === Compress checkbox ===
    let compress_check = gtk::CheckButton::with_label("Compress the image");
    compress_check.set_active(true);
    compress_check.set_margin_top(4);
    content.append(&compress_check);

    // === Caption field ===
    let caption_entry = gtk::Entry::new();
    caption_entry.set_placeholder_text(Some("Add a caption..."));
    content.append(&caption_entry);

    // === Bottom buttons ===
    let button_box = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    button_box.set_margin_top(12);
    button_box.set_halign(gtk::Align::End);
    button_box.set_hexpand(true);

    let cancel_button = gtk::Button::with_label("Cancel");
    cancel_button.set_hexpand(true);
    cancel_button.set_halign(gtk::Align::Start);

    let send_button = gtk::Button::with_label("Send");
    send_button.add_css_class("suggested-action");

    button_box.append(&cancel_button);
    button_box.append(&send_button);

    content.append(&button_box);

    toolbar_view.set_content(Some(&content));
    dialog.set_child(Some(&toolbar_view));

    // === Load initial preview ===
    if let Some(path) = paths_state.borrow().first() {
        if let Ok(texture) = gtk::gdk::Texture::from_filename(path) {
            preview_picture.set_paintable(Some(&texture));
        }
    }

    // === Connect compress checkbox ===
    {
        let compress = Rc::clone(&compress);
        compress_check.connect_toggled(move |check| {
            compress.set(check.is_active());
        });
    }

    // === Connect cancel ===
    {
        let dialog = dialog.clone();
        cancel_button.connect_clicked(move |_| {
            dialog.close();
        });
    }

    // === Connect send ===
    {
        let dialog = dialog.clone();
        let paths_state = Rc::clone(&paths_state);
        let compress = Rc::clone(&compress);
        let on_send = Rc::new(on_send);

        send_button.connect_clicked(move |_| {
            let caption = caption_entry.text().to_string();

            let result = PhotoSendResult {
                paths: paths_state.borrow().clone(),
                caption,
                compress: compress.get(),
            };

            on_send(result);
            dialog.close();
        });
    }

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

    // Present dialog
    if let Some(root) = parent.root() {
        if let Some(window) = root.downcast_ref::<gtk::Window>() {
            dialog.present(Some(window));
        }
    }
}

/// Checks if a path is an image file based on extension.
pub fn is_image_file(path: &std::path::Path) -> bool {
    let ext = path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase());

    matches!(ext.as_deref(), Some("jpg" | "jpeg" | "png" | "webp" | "gif" | "bmp"))
}
