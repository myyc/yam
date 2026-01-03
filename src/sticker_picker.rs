//! Sticker picker widget for selecting and sending stickers.

use adw::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

use crate::lottie_renderer::LottiePlayer;
use crate::telegram::{Sticker, StickerSet, StickerSetInfo, TelegramService};

/// Callback when a sticker is selected.
pub type StickerSelectedCallback = Box<dyn Fn(i32)>;  // sticker file_id

/// A sticker picker widget that shows installed sticker sets.
pub struct StickerPicker {
    popover: gtk::Popover,
    service: RefCell<Option<Rc<TelegramService>>>,
    on_sticker_selected: RefCell<Option<StickerSelectedCallback>>,
    sticker_sets: RefCell<Vec<StickerSetInfo>>,
    recent_stickers: RefCell<Vec<Sticker>>,
    content_stack: gtk::Stack,
    sets_tabs: gtk::Box,
    stickers_grid: gtk::FlowBox,
}

impl StickerPicker {
    pub fn new() -> Rc<Self> {
        let popover = gtk::Popover::new();
        popover.set_size_request(360, 320);

        let main_box = gtk::Box::new(gtk::Orientation::Vertical, 0);

        // Search entry
        let search = gtk::SearchEntry::new();
        search.set_placeholder_text(Some("Search stickers..."));
        search.set_margin_start(8);
        search.set_margin_end(8);
        search.set_margin_top(8);
        search.set_margin_bottom(8);
        main_box.append(&search);

        // Separator
        let sep = gtk::Separator::new(gtk::Orientation::Horizontal);
        main_box.append(&sep);

        // Sticker set tabs (horizontal scrollable)
        let tabs_scroll = gtk::ScrolledWindow::new();
        tabs_scroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Never);
        tabs_scroll.set_min_content_height(48);

        let sets_tabs = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        sets_tabs.set_margin_start(8);
        sets_tabs.set_margin_end(8);
        sets_tabs.set_margin_top(4);
        sets_tabs.set_margin_bottom(4);

        // Recent stickers tab (clock icon)
        let recent_btn = gtk::Button::from_icon_name("document-open-recent-symbolic");
        recent_btn.add_css_class("flat");
        recent_btn.add_css_class("circular");
        recent_btn.set_tooltip_text(Some("Recent stickers"));
        sets_tabs.append(&recent_btn);

        tabs_scroll.set_child(Some(&sets_tabs));
        main_box.append(&tabs_scroll);

        // Separator
        let sep2 = gtk::Separator::new(gtk::Orientation::Horizontal);
        main_box.append(&sep2);

        // Content area (stack for switching between recent and sets)
        let content_stack = gtk::Stack::new();
        content_stack.set_transition_type(gtk::StackTransitionType::Crossfade);

        // Scrolled area for stickers grid
        let stickers_scroll = gtk::ScrolledWindow::new();
        stickers_scroll.set_vexpand(true);
        stickers_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);

        let stickers_grid = gtk::FlowBox::new();
        stickers_grid.set_max_children_per_line(5);
        stickers_grid.set_min_children_per_line(4);
        stickers_grid.set_selection_mode(gtk::SelectionMode::None);
        stickers_grid.set_homogeneous(true);
        stickers_grid.set_row_spacing(2);
        stickers_grid.set_column_spacing(2);
        stickers_grid.set_margin_start(4);
        stickers_grid.set_margin_end(4);
        stickers_grid.set_margin_top(4);
        stickers_grid.set_margin_bottom(4);

        stickers_scroll.set_child(Some(&stickers_grid));
        content_stack.add_named(&stickers_scroll, Some("stickers"));

        // Loading indicator
        let loading_box = gtk::Box::new(gtk::Orientation::Vertical, 12);
        loading_box.set_valign(gtk::Align::Center);
        loading_box.set_halign(gtk::Align::Center);
        let spinner = gtk::Spinner::new();
        spinner.start();
        spinner.set_size_request(32, 32);
        loading_box.append(&spinner);
        let loading_label = gtk::Label::new(Some("Loading stickers..."));
        loading_label.add_css_class("dim-label");
        loading_box.append(&loading_label);
        content_stack.add_named(&loading_box, Some("loading"));

        // Empty state
        let empty_box = gtk::Box::new(gtk::Orientation::Vertical, 12);
        empty_box.set_valign(gtk::Align::Center);
        empty_box.set_halign(gtk::Align::Center);
        let empty_icon = gtk::Image::from_icon_name("emoji-symbols-symbolic");
        empty_icon.set_pixel_size(48);
        empty_icon.add_css_class("dim-label");
        empty_box.append(&empty_icon);
        let empty_label = gtk::Label::new(Some("No stickers installed"));
        empty_label.add_css_class("dim-label");
        empty_box.append(&empty_label);
        content_stack.add_named(&empty_box, Some("empty"));

        content_stack.set_visible_child_name("loading");
        main_box.append(&content_stack);

        popover.set_child(Some(&main_box));

        let picker = Rc::new(Self {
            popover,
            service: RefCell::new(None),
            on_sticker_selected: RefCell::new(None),
            sticker_sets: RefCell::new(Vec::new()),
            recent_stickers: RefCell::new(Vec::new()),
            content_stack,
            sets_tabs,
            stickers_grid,
        });

        // Connect recent button
        let picker_weak = Rc::downgrade(&picker);
        recent_btn.connect_clicked(move |_| {
            if let Some(picker) = picker_weak.upgrade() {
                picker.show_recent_stickers();
            }
        });

        picker
    }

    /// Sets the Telegram service for loading stickers.
    pub fn set_service(self: &Rc<Self>, service: Rc<TelegramService>) {
        *self.service.borrow_mut() = Some(Rc::clone(&service));

        // Connect callbacks
        let picker_weak = Rc::downgrade(self);
        service.connect_sticker_sets(Box::new(move |sets| {
            if let Some(picker) = picker_weak.upgrade() {
                picker.on_sticker_sets_loaded(sets);
            }
        }));

        let picker_weak = Rc::downgrade(self);
        service.connect_stickers(Box::new(move |stickers| {
            if let Some(picker) = picker_weak.upgrade() {
                picker.on_stickers_loaded(stickers);
            }
        }));

        let picker_weak = Rc::downgrade(self);
        service.connect_sticker_set(Box::new(move |set| {
            if let Some(picker) = picker_weak.upgrade() {
                picker.on_sticker_set_loaded(set);
            }
        }));
    }

    /// Sets the callback for when a sticker is selected.
    pub fn connect_sticker_selected(&self, callback: StickerSelectedCallback) {
        *self.on_sticker_selected.borrow_mut() = Some(callback);
    }

    /// Gets the popover widget.
    pub fn popover(&self) -> &gtk::Popover {
        &self.popover
    }

    /// Loads stickers when the picker is opened.
    pub fn load_stickers(&self) {
        self.content_stack.set_visible_child_name("loading");

        if let Some(service) = self.service.borrow().as_ref() {
            service.get_installed_sticker_sets();
            service.get_recent_stickers();
        }
    }

    fn on_sticker_sets_loaded(self: &Rc<Self>, sets: Vec<StickerSetInfo>) {
        *self.sticker_sets.borrow_mut() = sets.clone();

        // Clear existing tabs (except recent)
        while let Some(child) = self.sets_tabs.last_child() {
            if let Some(first) = self.sets_tabs.first_child() {
                if child != first {
                    self.sets_tabs.remove(&child);
                } else {
                    break;
                }
            } else {
                break;
            }
        }

        if sets.is_empty() {
            self.content_stack.set_visible_child_name("empty");
            return;
        }

        // Add a tab button for each sticker set
        for set in sets.iter() {
            let btn = gtk::Button::new();
            btn.add_css_class("flat");
            btn.add_css_class("circular");
            btn.set_tooltip_text(Some(&set.title));
            btn.set_size_request(40, 40);

            // Try to use thumbnail if available
            let mut shown = false;
            if let Some(ref thumb) = set.thumbnail {
                if let Some(ref path) = thumb.local_path {
                    if std::path::Path::new(path).exists() {
                        if path.ends_with(".tgs") {
                            // Animated thumbnail - use LottiePlayer
                            let player = LottiePlayer::new_with_size(32, 32);
                            if player.load_tgs(path) {
                                btn.set_child(Some(player.picture()));
                                shown = true;
                                // Store player to keep it alive
                                unsafe {
                                    btn.set_data("lottie_player", player);
                                }
                            }
                        } else if let Ok(pixbuf) = gtk::gdk_pixbuf::Pixbuf::from_file(path) {
                            let texture = gtk::gdk::Texture::for_pixbuf(&pixbuf);
                            let picture = gtk::Picture::for_paintable(&texture);
                            picture.set_can_shrink(true);
                            picture.set_content_fit(gtk::ContentFit::Contain);
                            picture.set_size_request(32, 32);
                            btn.set_child(Some(&picture));
                            shown = true;
                        }
                    }
                }
                // Request download if not downloaded
                if !shown && !thumb.is_downloaded && thumb.id != 0 {
                    if let Some(service) = self.service.borrow().as_ref() {
                        service.download_file(thumb.id, 10);
                    }
                }
            }

            // Fall back to first letter if no thumbnail
            if !shown {
                let label = gtk::Label::new(Some(&set.title.chars().next().unwrap_or('?').to_string()));
                btn.set_child(Some(&label));
            }

            let set_id = set.id;
            let picker_weak = Rc::downgrade(self);
            btn.connect_clicked(move |_| {
                if let Some(picker) = picker_weak.upgrade() {
                    picker.load_sticker_set(set_id);
                }
            });

            self.sets_tabs.append(&btn);
        }

        // Load the first sticker set
        if let Some(first) = sets.first() {
            self.load_sticker_set(first.id);
        }
    }

    fn on_stickers_loaded(self: &Rc<Self>, stickers: Vec<Sticker>) {
        // This is for recent stickers
        *self.recent_stickers.borrow_mut() = stickers;
    }

    fn on_sticker_set_loaded(self: &Rc<Self>, set: StickerSet) {
        self.display_stickers(&set.stickers);
    }

    fn load_sticker_set(&self, set_id: i64) {
        self.content_stack.set_visible_child_name("loading");

        if let Some(service) = self.service.borrow().as_ref() {
            service.get_sticker_set(set_id);
        }
    }

    fn show_recent_stickers(self: &Rc<Self>) {
        let stickers = self.recent_stickers.borrow().clone();
        if stickers.is_empty() {
            // Try to load them
            if let Some(service) = self.service.borrow().as_ref() {
                service.get_recent_stickers();
            }
        } else {
            self.display_stickers(&stickers);
        }
    }

    fn display_stickers(self: &Rc<Self>, stickers: &[Sticker]) {
        // Clear grid
        while let Some(child) = self.stickers_grid.first_child() {
            self.stickers_grid.remove(&child);
        }

        if stickers.is_empty() {
            self.content_stack.set_visible_child_name("empty");
            return;
        }

        // Download sticker thumbnails and add to grid
        for sticker in stickers.iter() {
            let btn = self.create_sticker_button(sticker);
            self.stickers_grid.append(&btn);
        }

        self.content_stack.set_visible_child_name("stickers");
    }

    fn create_sticker_button(self: &Rc<Self>, sticker: &Sticker) -> gtk::Button {
        let btn = gtk::Button::new();
        btn.add_css_class("flat");
        btn.set_size_request(68, 68);

        // Try to show thumbnail or sticker
        let path = sticker.thumbnail.as_ref()
            .and_then(|t| t.local_path.as_ref())
            .or_else(|| sticker.sticker_file.as_ref().and_then(|s| s.local_path.as_ref()));

        if let Some(path) = path {
            if path.ends_with(".tgs") {
                // Animated sticker - use LottiePlayer
                let player = LottiePlayer::new_with_size(60, 60);
                if player.load_tgs(path) {
                    btn.set_child(Some(player.picture()));

                    // Start animation on hover
                    let player_clone = Rc::clone(&player);
                    let motion = gtk::EventControllerMotion::new();
                    motion.connect_enter(move |_, _, _| {
                        player_clone.play();
                    });

                    let player_clone = Rc::clone(&player);
                    motion.connect_leave(move |_| {
                        player_clone.stop();
                    });

                    btn.add_controller(motion);

                    // Keep player alive by storing it in the button's data
                    unsafe {
                        btn.set_data("lottie_player", player);
                    }
                } else {
                    // Fallback to emoji if loading fails
                    let label = gtk::Label::new(Some(&sticker.emoji));
                    label.set_css_classes(&["title-1"]);
                    btn.set_child(Some(&label));
                }
            } else {
                // Static sticker - load via Pixbuf for better format support
                let mut shown = false;
                if std::path::Path::new(path).exists() {
                    if let Ok(pixbuf) = gtk::gdk_pixbuf::Pixbuf::from_file(path) {
                        let texture = gtk::gdk::Texture::for_pixbuf(&pixbuf);
                        let picture = gtk::Picture::for_paintable(&texture);
                        picture.set_can_shrink(true);
                        picture.set_content_fit(gtk::ContentFit::Contain);
                        picture.set_size_request(60, 60);
                        btn.set_child(Some(&picture));
                        shown = true;
                    }
                }
                if !shown {
                    // Fallback to emoji
                    let label = gtk::Label::new(Some(&sticker.emoji));
                    label.set_css_classes(&["title-1"]);
                    btn.set_child(Some(&label));
                }
            }
        } else {
            // Download if needed, show emoji as placeholder
            if let Some(ref thumb) = sticker.thumbnail {
                if !thumb.is_downloaded && thumb.id != 0 {
                    if let Some(service) = self.service.borrow().as_ref() {
                        service.download_file(thumb.id, 10);
                    }
                }
            }

            let label = gtk::Label::new(Some(&sticker.emoji));
            label.set_css_classes(&["title-1"]);
            btn.set_child(Some(&label));
        }

        // Connect click to send sticker
        let sticker_id = sticker.id;
        let picker_weak = Rc::downgrade(self);
        btn.connect_clicked(move |_| {
            if let Some(picker) = picker_weak.upgrade() {
                if let Some(callback) = picker.on_sticker_selected.borrow().as_ref() {
                    callback(sticker_id);
                }
                picker.popover.popdown();
            }
        });

        btn
    }
}
