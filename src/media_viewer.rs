use adw::prelude::*;
use adw::subclass::prelude::*;
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};

use crate::telegram::MediaItem;

/// Delay in seconds before hiding overlays after mouse stops
const OVERLAY_HIDE_DELAY: u32 = 3;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct MediaViewer {
        /// Content container for the media
        pub content_box: RefCell<Option<gtk::Box>>,
        /// Current picture widget (for photos or video frames)
        pub picture: RefCell<Option<gtk::Picture>>,
        /// Media file for video playback
        pub media_file: RefCell<Option<gtk::MediaFile>>,
        /// Video controls container
        pub controls_box: RefCell<Option<gtk::Box>>,
        /// Play/pause button
        pub play_button: RefCell<Option<gtk::Button>>,
        /// Progress bar for video
        pub progress_scale: RefCell<Option<gtk::Scale>>,
        /// Time label (current / total)
        pub time_label: RefCell<Option<gtk::Label>>,
        /// Position label ("3 of 15")
        pub position_label: RefCell<Option<gtk::Label>>,
        /// Caption label
        pub caption_label: RefCell<Option<gtk::Label>>,
        /// Close button
        pub close_button: RefCell<Option<gtk::Button>>,
        /// Navigation buttons
        pub nav_left: RefCell<Option<gtk::Button>>,
        pub nav_right: RefCell<Option<gtk::Button>>,
        /// All media items for navigation
        pub media_items: RefCell<Vec<MediaItem>>,
        /// Current index in media_items
        pub current_index: RefCell<usize>,
        /// Flag to prevent progress scale feedback loop
        pub updating_progress: RefCell<bool>,
        /// Timeout source ID for hiding overlays
        pub hide_timeout: RefCell<Option<glib::SourceId>>,
        /// Whether overlays are currently visible
        pub overlays_visible: Cell<bool>,
        /// Last mouse position for motion detection
        pub last_mouse_pos: Cell<(f64, f64)>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for MediaViewer {
        const NAME: &'static str = "MediaViewer";
        type Type = super::MediaViewer;
        type ParentType = gtk::Box;
    }

    impl ObjectImpl for MediaViewer {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().setup_ui();
        }
    }
    impl WidgetImpl for MediaViewer {}
    impl BoxImpl for MediaViewer {}
}

glib::wrapper! {
    pub struct MediaViewer(ObjectSubclass<imp::MediaViewer>)
        @extends gtk::Box, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

impl MediaViewer {
    pub fn new() -> Self {
        glib::Object::builder()
            .property("orientation", gtk::Orientation::Vertical)
            .build()
    }

    fn setup_ui(&self) {
        let imp = self.imp();

        // Dark overlay background
        self.add_css_class("media-viewer-overlay");
        self.set_vexpand(true);
        self.set_hexpand(true);
        self.set_valign(gtk::Align::Fill);
        self.set_halign(gtk::Align::Fill);

        // Main overlay container
        let overlay = gtk::Overlay::new();
        overlay.set_vexpand(true);
        overlay.set_hexpand(true);

        // Content box for media display
        let content_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
        content_box.set_vexpand(true);
        content_box.set_hexpand(true);
        content_box.set_valign(gtk::Align::Center);
        content_box.set_halign(gtk::Align::Center);
        overlay.set_child(Some(&content_box));
        *imp.content_box.borrow_mut() = Some(content_box);

        // Close button (top-right)
        let close_btn = gtk::Button::from_icon_name("window-close-symbolic");
        close_btn.add_css_class("osd");
        close_btn.add_css_class("circular");
        close_btn.set_halign(gtk::Align::End);
        close_btn.set_valign(gtk::Align::Start);
        close_btn.set_margin_top(16);
        close_btn.set_margin_end(16);
        let viewer_weak = self.downgrade();
        close_btn.connect_clicked(move |_| {
            if let Some(viewer) = viewer_weak.upgrade() {
                viewer.close();
            }
        });
        overlay.add_overlay(&close_btn);
        *imp.close_button.borrow_mut() = Some(close_btn);

        // Position label (top-center) - "3 of 15"
        let position_label = gtk::Label::new(None);
        position_label.add_css_class("osd");
        position_label.set_halign(gtk::Align::Center);
        position_label.set_valign(gtk::Align::Start);
        position_label.set_margin_top(16);
        overlay.add_overlay(&position_label);
        *imp.position_label.borrow_mut() = Some(position_label);

        // Navigation buttons
        let nav_left = gtk::Button::from_icon_name("go-previous-symbolic");
        nav_left.add_css_class("osd");
        nav_left.add_css_class("circular");
        nav_left.set_halign(gtk::Align::Start);
        nav_left.set_valign(gtk::Align::Center);
        nav_left.set_margin_start(16);
        let viewer_weak = self.downgrade();
        nav_left.connect_clicked(move |_| {
            if let Some(viewer) = viewer_weak.upgrade() {
                viewer.navigate(-1);
            }
        });
        overlay.add_overlay(&nav_left);
        *imp.nav_left.borrow_mut() = Some(nav_left);

        let nav_right = gtk::Button::from_icon_name("go-next-symbolic");
        nav_right.add_css_class("osd");
        nav_right.add_css_class("circular");
        nav_right.set_halign(gtk::Align::End);
        nav_right.set_valign(gtk::Align::Center);
        nav_right.set_margin_end(16);
        let viewer_weak = self.downgrade();
        nav_right.connect_clicked(move |_| {
            if let Some(viewer) = viewer_weak.upgrade() {
                viewer.navigate(1);
            }
        });
        overlay.add_overlay(&nav_right);
        *imp.nav_right.borrow_mut() = Some(nav_right);

        // Caption label (bottom, above controls)
        let caption_label = gtk::Label::new(None);
        caption_label.add_css_class("osd");
        caption_label.set_wrap(true);
        caption_label.set_halign(gtk::Align::Center);
        caption_label.set_valign(gtk::Align::End);
        caption_label.set_margin_bottom(100);
        caption_label.set_margin_start(40);
        caption_label.set_margin_end(40);
        caption_label.set_max_width_chars(80);
        caption_label.set_visible(false);
        overlay.add_overlay(&caption_label);
        *imp.caption_label.borrow_mut() = Some(caption_label);

        // Video controls bar (bottom-center)
        let controls_box = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        controls_box.add_css_class("osd");
        controls_box.add_css_class("toolbar");
        controls_box.set_halign(gtk::Align::Center);
        controls_box.set_valign(gtk::Align::End);
        controls_box.set_margin_bottom(32);
        controls_box.set_margin_start(40);
        controls_box.set_margin_end(40);
        controls_box.set_visible(false);

        // Play/pause button
        let play_button = gtk::Button::from_icon_name("media-playback-pause-symbolic");
        play_button.add_css_class("circular");
        let viewer_weak = self.downgrade();
        play_button.connect_clicked(move |_| {
            if let Some(viewer) = viewer_weak.upgrade() {
                viewer.toggle_playback();
            }
        });
        controls_box.append(&play_button);
        *imp.play_button.borrow_mut() = Some(play_button);

        // Progress scale
        let progress_scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 1.0, 0.001);
        progress_scale.set_hexpand(true);
        progress_scale.set_width_request(300);
        progress_scale.set_draw_value(false);
        let viewer_weak = self.downgrade();
        progress_scale.connect_value_changed(move |scale| {
            if let Some(viewer) = viewer_weak.upgrade() {
                viewer.on_progress_changed(scale.value());
            }
        });
        controls_box.append(&progress_scale);
        *imp.progress_scale.borrow_mut() = Some(progress_scale);

        // Time label
        let time_label = gtk::Label::new(Some("0:00 / 0:00"));
        time_label.add_css_class("caption");
        time_label.set_width_request(90);
        controls_box.append(&time_label);
        *imp.time_label.borrow_mut() = Some(time_label);

        overlay.add_overlay(&controls_box);
        *imp.controls_box.borrow_mut() = Some(controls_box);

        self.append(&overlay);

        // Keyboard controls
        let key_controller = gtk::EventControllerKey::new();
        let viewer_weak = self.downgrade();
        key_controller.connect_key_pressed(move |_, key, _, _| {
            if let Some(viewer) = viewer_weak.upgrade() {
                match key {
                    gtk::gdk::Key::Escape => {
                        viewer.close();
                        return glib::Propagation::Stop;
                    }
                    gtk::gdk::Key::Left => {
                        viewer.navigate(-1);
                        return glib::Propagation::Stop;
                    }
                    gtk::gdk::Key::Right => {
                        viewer.navigate(1);
                        return glib::Propagation::Stop;
                    }
                    gtk::gdk::Key::space => {
                        viewer.toggle_playback();
                        return glib::Propagation::Stop;
                    }
                    _ => {}
                }
            }
            glib::Propagation::Proceed
        });
        self.add_controller(key_controller);

        // Click on overlay background to close (but not on controls or content)
        let gesture = gtk::GestureClick::new();
        let viewer_weak = self.downgrade();
        gesture.connect_released(move |_, _, x, y| {
            if let Some(viewer) = viewer_weak.upgrade() {
                // Check if click is outside the content area
                if let Some(content_box) = viewer.imp().content_box.borrow().as_ref() {
                    // Get content_box position using compute_point (modern GTK4 approach)
                    let point = gtk::graphene::Point::new(0.0, 0.0);
                    if let Some(transformed) = content_box.compute_point(&viewer, &point) {
                        let content_x = transformed.x() as f64;
                        let content_y = transformed.y() as f64;
                        let content_w = content_box.width() as f64;
                        let content_h = content_box.height() as f64;

                        // Close if click is outside content area
                        let in_content = x >= content_x && x <= content_x + content_w
                            && y >= content_y && y <= content_y + content_h;

                        if !in_content {
                            viewer.close();
                        }
                    }
                }
            }
        });
        self.add_controller(gesture);

        // Motion controller to show overlays on mouse movement
        let motion = gtk::EventControllerMotion::new();
        let viewer_weak = self.downgrade();
        motion.connect_motion(move |_, x, y| {
            if let Some(viewer) = viewer_weak.upgrade() {
                let imp = viewer.imp();
                let (last_x, last_y) = imp.last_mouse_pos.get();

                // Only trigger if mouse actually moved (threshold to avoid float precision issues)
                let dx = (x - last_x).abs();
                let dy = (y - last_y).abs();
                if dx > 2.0 || dy > 2.0 {
                    imp.last_mouse_pos.set((x, y));
                    viewer.show_overlays();
                    viewer.reset_hide_timer();
                }
            }
        });
        self.add_controller(motion);

        // Make widget focusable for keyboard events
        self.set_focusable(true);
        self.set_focus_on_click(true);

        // Start with overlays visible
        imp.overlays_visible.set(true);
    }

    /// Shows all overlay elements (controls, caption, buttons).
    fn show_overlays(&self) {
        let imp = self.imp();
        if imp.overlays_visible.get() {
            return;
        }
        imp.overlays_visible.set(true);

        if let Some(btn) = imp.close_button.borrow().as_ref() {
            btn.set_visible(true);
        }
        if let Some(label) = imp.position_label.borrow().as_ref() {
            // Only show if there are multiple items
            let len = imp.media_items.borrow().len();
            label.set_visible(len > 1);
        }
        if let Some(label) = imp.caption_label.borrow().as_ref() {
            // Only show if there's a caption
            let has_caption = !label.text().is_empty();
            label.set_visible(has_caption);
        }
        if let Some(nav) = imp.nav_left.borrow().as_ref() {
            let index = *imp.current_index.borrow();
            nav.set_visible(index > 0);
        }
        if let Some(nav) = imp.nav_right.borrow().as_ref() {
            let index = *imp.current_index.borrow();
            let len = imp.media_items.borrow().len();
            nav.set_visible(index < len.saturating_sub(1));
        }
        if let Some(controls) = imp.controls_box.borrow().as_ref() {
            // Only show for videos
            if imp.media_file.borrow().is_some() {
                controls.set_visible(true);
            }
        }
    }

    /// Hides overlay elements (caption, position label, nav buttons).
    fn hide_overlays(&self) {
        let imp = self.imp();
        imp.overlays_visible.set(false);

        // Keep close button visible - user needs to be able to close
        // Hide other overlays
        if let Some(label) = imp.position_label.borrow().as_ref() {
            label.set_visible(false);
        }
        if let Some(label) = imp.caption_label.borrow().as_ref() {
            label.set_visible(false);
        }
        if let Some(nav) = imp.nav_left.borrow().as_ref() {
            nav.set_visible(false);
        }
        if let Some(nav) = imp.nav_right.borrow().as_ref() {
            nav.set_visible(false);
        }
        if let Some(controls) = imp.controls_box.borrow().as_ref() {
            controls.set_visible(false);
        }
    }

    /// Resets the timer that hides overlays after inactivity.
    fn reset_hide_timer(&self) {
        let imp = self.imp();

        // Cancel existing timeout
        if let Some(source_id) = imp.hide_timeout.borrow_mut().take() {
            source_id.remove();
        }

        // Start new timeout
        let viewer_weak = self.downgrade();
        let source_id = glib::timeout_add_seconds_local_once(OVERLAY_HIDE_DELAY, move || {
            if let Some(viewer) = viewer_weak.upgrade() {
                viewer.hide_overlays();
                *viewer.imp().hide_timeout.borrow_mut() = None;
            }
        });
        *imp.hide_timeout.borrow_mut() = Some(source_id);
    }

    /// Shows media by message ID, finding the index in the items list.
    pub fn show_media_by_id(&self, items: Vec<MediaItem>, message_id: i64) {
        let index = items.iter()
            .position(|m| m.message_id() == message_id)
            .unwrap_or(0);
        self.show_media(items, index);
    }

    /// Shows media at the given index.
    pub fn show_media(&self, items: Vec<MediaItem>, index: usize) {
        let imp = self.imp();
        *imp.media_items.borrow_mut() = items;
        *imp.current_index.borrow_mut() = index;
        self.display_current();
        self.set_visible(true);
        self.grab_focus();

        // Show overlays and start hide timer
        imp.overlays_visible.set(true);
        self.reset_hide_timer();
    }

    /// Displays the current media item.
    fn display_current(&self) {
        let imp = self.imp();
        let items = imp.media_items.borrow();
        let index = *imp.current_index.borrow();
        let len = items.len();

        // Update navigation button visibility
        if let Some(nav_left) = imp.nav_left.borrow().as_ref() {
            nav_left.set_visible(index > 0);
        }
        if let Some(nav_right) = imp.nav_right.borrow().as_ref() {
            nav_right.set_visible(index < len.saturating_sub(1));
        }

        // Update position label
        if let Some(label) = imp.position_label.borrow().as_ref() {
            if len > 1 {
                label.set_text(&format!("{} of {}", index + 1, len));
                label.set_visible(true);
            } else {
                label.set_visible(false);
            }
        }

        // Stop any existing video playback
        if let Some(mf) = imp.media_file.borrow().as_ref() {
            mf.pause();
        }

        // Clear picture's paintable before removing
        if let Some(picture) = imp.picture.borrow().as_ref() {
            picture.set_paintable(gtk::gdk::Paintable::NONE);
        }

        // Clear content
        if let Some(content_box) = imp.content_box.borrow().as_ref() {
            while let Some(child) = content_box.first_child() {
                content_box.remove(&child);
            }
        }

        // Now safe to drop references
        *imp.picture.borrow_mut() = None;
        *imp.media_file.borrow_mut() = None;

        let Some(item) = items.get(index) else {
            return;
        };

        // Update caption text (visibility controlled by show/hide overlays)
        let caption = item.caption();
        if let Some(label) = imp.caption_label.borrow().as_ref() {
            label.set_text(caption);
            // Only show if overlays are visible and caption is non-empty
            label.set_visible(imp.overlays_visible.get() && !caption.is_empty());
        }

        // Display based on type
        match item {
            MediaItem::Photo { .. } => {
                self.display_photo(item.best_path());
                if let Some(controls) = imp.controls_box.borrow().as_ref() {
                    controls.set_visible(false);
                }
            }
            MediaItem::Video { .. } => {
                self.display_video(item.best_path());
                // Show controls only if overlays are visible
                if let Some(controls) = imp.controls_box.borrow().as_ref() {
                    controls.set_visible(imp.overlays_visible.get());
                }
            }
        }
    }

    /// Displays a photo.
    fn display_photo(&self, path: Option<&String>) {
        let imp = self.imp();

        let picture = gtk::Picture::new();
        picture.set_can_shrink(true);
        picture.set_content_fit(gtk::ContentFit::Contain);
        picture.set_vexpand(true);
        picture.set_hexpand(true);
        picture.set_margin_start(40);
        picture.set_margin_end(40);
        picture.set_margin_top(40);
        picture.set_margin_bottom(40);

        if let Some(path) = path {
            picture.set_filename(Some(path));
        }

        if let Some(content_box) = imp.content_box.borrow().as_ref() {
            content_box.append(&picture);
        }

        *imp.picture.borrow_mut() = Some(picture);
    }

    /// Displays a video with playback.
    fn display_video(&self, path: Option<&String>) {
        let imp = self.imp();

        let Some(path) = path else {
            // No video path - show placeholder
            let label = gtk::Label::new(Some("Video not downloaded"));
            label.add_css_class("dim-label");
            if let Some(content_box) = imp.content_box.borrow().as_ref() {
                content_box.append(&label);
            }
            return;
        };

        let file = gio::File::for_path(path);
        let media_file = gtk::MediaFile::for_file(&file);
        media_file.set_loop(false);
        media_file.set_muted(false);

        let picture = gtk::Picture::for_paintable(&media_file);
        picture.set_can_shrink(true);
        picture.set_content_fit(gtk::ContentFit::Contain);
        picture.set_vexpand(true);
        picture.set_hexpand(true);
        picture.set_margin_start(40);
        picture.set_margin_end(40);
        picture.set_margin_top(40);
        picture.set_margin_bottom(40);

        if let Some(content_box) = imp.content_box.borrow().as_ref() {
            content_box.append(&picture);
        }

        // Connect to timestamp changes for progress updates
        let viewer_weak = self.downgrade();
        media_file.connect_timestamp_notify(move |mf| {
            if let Some(viewer) = viewer_weak.upgrade() {
                viewer.update_progress(mf);
            }
        });

        // Connect to duration for initial setup
        let viewer_weak = self.downgrade();
        media_file.connect_duration_notify(move |mf| {
            if let Some(viewer) = viewer_weak.upgrade() {
                viewer.update_progress(mf);
            }
        });

        // Connect to playing state for play/pause button icon
        let viewer_weak = self.downgrade();
        media_file.connect_playing_notify(move |mf| {
            if let Some(viewer) = viewer_weak.upgrade() {
                viewer.update_play_button(mf.is_playing());
            }
        });

        // Start playback
        media_file.play();

        *imp.picture.borrow_mut() = Some(picture);
        *imp.media_file.borrow_mut() = Some(media_file);
    }

    /// Navigates to adjacent media.
    fn navigate(&self, direction: i32) {
        let imp = self.imp();
        let len = imp.media_items.borrow().len();
        let mut index = *imp.current_index.borrow();

        if direction < 0 && index > 0 {
            index -= 1;
        } else if direction > 0 && index < len.saturating_sub(1) {
            index += 1;
        } else {
            return;
        }

        *imp.current_index.borrow_mut() = index;
        self.display_current();
    }

    /// Toggles video playback.
    fn toggle_playback(&self) {
        let imp = self.imp();
        if let Some(mf) = imp.media_file.borrow().as_ref() {
            if mf.is_playing() {
                mf.pause();
            } else {
                mf.play();
            }
        }
    }

    /// Updates the play button icon.
    fn update_play_button(&self, is_playing: bool) {
        let imp = self.imp();
        if let Some(btn) = imp.play_button.borrow().as_ref() {
            btn.set_icon_name(if is_playing {
                "media-playback-pause-symbolic"
            } else {
                "media-playback-start-symbolic"
            });
        }
    }

    /// Updates progress bar and time label from media file.
    fn update_progress(&self, media_file: &gtk::MediaFile) {
        let imp = self.imp();
        *imp.updating_progress.borrow_mut() = true;

        let timestamp = media_file.timestamp();
        let duration = media_file.duration();

        if duration > 0 {
            let progress = timestamp as f64 / duration as f64;
            if let Some(scale) = imp.progress_scale.borrow().as_ref() {
                scale.set_value(progress);
            }
        }

        // Format time as M:SS
        let current_secs = (timestamp / 1_000_000) as i32;
        let total_secs = (duration / 1_000_000) as i32;
        let time_str = format!(
            "{}:{:02} / {}:{:02}",
            current_secs / 60, current_secs % 60,
            total_secs / 60, total_secs % 60
        );
        if let Some(label) = imp.time_label.borrow().as_ref() {
            label.set_text(&time_str);
        }

        *imp.updating_progress.borrow_mut() = false;
    }

    /// Called when user changes the progress scale.
    fn on_progress_changed(&self, value: f64) {
        let imp = self.imp();

        // Don't seek if we're just updating from playback
        if *imp.updating_progress.borrow() {
            return;
        }

        if let Some(mf) = imp.media_file.borrow().as_ref() {
            let duration = mf.duration();
            if duration > 0 {
                let timestamp = (value * duration as f64) as i64;
                mf.seek(timestamp);
            }
        }
    }

    /// Closes the viewer.
    pub fn close(&self) {
        let imp = self.imp();

        // Cancel any pending hide timer
        if let Some(source_id) = imp.hide_timeout.borrow_mut().take() {
            source_id.remove();
        }

        // First, stop video playback but keep the reference
        if let Some(mf) = imp.media_file.borrow().as_ref() {
            mf.pause();
        }

        // Clear the picture's paintable before removing it
        if let Some(picture) = imp.picture.borrow().as_ref() {
            picture.set_paintable(gtk::gdk::Paintable::NONE);
        }

        // Clear content (removes picture widget from tree)
        if let Some(content_box) = imp.content_box.borrow().as_ref() {
            while let Some(child) = content_box.first_child() {
                content_box.remove(&child);
            }
        }

        // Now safe to drop the picture and media_file
        *imp.picture.borrow_mut() = None;
        *imp.media_file.borrow_mut() = None;
        imp.media_items.borrow_mut().clear();

        self.set_visible(false);
    }
}

impl Default for MediaViewer {
    fn default() -> Self {
        Self::new()
    }
}
