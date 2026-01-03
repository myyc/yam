#![allow(dead_code)]
//! Login flow UI for Telegram authentication.
//!
//! Uses AdwNavigationView for a wizard-style flow:
//! 1. Phone number entry
//! 2. Verification code
//! 3. 2FA password (if enabled)

use adw::prelude::*;
use gtk::glib;
use std::cell::RefCell;
use std::rc::Rc;

use crate::telegram::{AuthState, TelegramService};

/// Callback when login is complete.
pub type LoginCompleteCallback = Box<dyn Fn()>;

/// The login window that handles the authentication flow.
pub struct LoginWindow {
    window: adw::Window,
    nav_view: adw::NavigationView,
    service: Rc<TelegramService>,
    phone_entry: gtk::Entry,
    phone_button: gtk::Button,
    code_entry: gtk::Entry,
    code_button: gtk::Button,
    password_entry: gtk::PasswordEntry,
    password_button: gtk::Button,
    on_complete: RefCell<Option<LoginCompleteCallback>>,
}

impl LoginWindow {
    pub fn new(parent: &impl IsA<gtk::Window>, service: Rc<TelegramService>) -> Rc<Self> {
        let window = adw::Window::new();
        window.set_title(Some("Login to Telegram"));
        window.set_default_size(400, 500);
        window.set_modal(true);
        window.set_transient_for(Some(parent));

        let nav_view = adw::NavigationView::new();

        // Create entries and buttons upfront so we can store references
        let phone_entry = gtk::Entry::new();
        let phone_button = gtk::Button::with_label("Continue");
        let code_entry = gtk::Entry::new();
        let code_button = gtk::Button::with_label("Continue");
        let password_entry = gtk::PasswordEntry::new();
        let password_button = gtk::Button::with_label("Continue");

        let login_window = Rc::new(Self {
            window,
            nav_view: nav_view.clone(),
            service,
            phone_entry,
            phone_button,
            code_entry,
            code_button,
            password_entry,
            password_button,
            on_complete: RefCell::new(None),
        });

        // Build pages
        let phone_page = login_window.build_phone_page();
        let code_page = login_window.build_code_page();
        let password_page = login_window.build_password_page();

        nav_view.add(&phone_page);
        nav_view.add(&code_page);
        nav_view.add(&password_page);

        login_window.window.set_content(Some(&nav_view));

        // Connect to auth state changes
        let lw = Rc::clone(&login_window);
        login_window.service.connect_auth_state(Box::new(move |state| {
            lw.handle_auth_state(state);
        }));

        // Check current auth state in case we missed the initial update
        let current_state = login_window.service.auth_state();
        login_window.handle_auth_state(current_state);

        login_window
    }

    /// Sets the callback for when login is complete.
    pub fn connect_complete(&self, callback: LoginCompleteCallback) {
        *self.on_complete.borrow_mut() = Some(callback);
    }

    /// Shows the login window.
    pub fn present(&self) {
        self.window.present();
    }

    /// Closes the login window.
    pub fn close(&self) {
        self.window.close();
    }

    fn build_phone_page(self: &Rc<Self>) -> adw::NavigationPage {
        let toolbar_view = adw::ToolbarView::new();

        let header = adw::HeaderBar::new();
        toolbar_view.add_top_bar(&header);

        let content = gtk::Box::new(gtk::Orientation::Vertical, 24);
        content.set_margin_start(24);
        content.set_margin_end(24);
        content.set_margin_top(48);
        content.set_margin_bottom(24);
        content.set_valign(gtk::Align::Center);

        // Icon
        let icon = gtk::Image::from_icon_name("call-start-symbolic");
        icon.set_pixel_size(64);
        icon.add_css_class("dim-label");
        content.append(&icon);

        // Title
        let title = gtk::Label::new(Some("Your Phone Number"));
        title.add_css_class("title-1");
        content.append(&title);

        // Subtitle
        let subtitle = gtk::Label::new(Some("Please enter your phone number\nwith country code."));
        subtitle.add_css_class("dim-label");
        subtitle.set_justify(gtk::Justification::Center);
        content.append(&subtitle);

        // Phone entry
        self.phone_entry.set_placeholder_text(Some("+1 234 567 8900"));
        self.phone_entry.set_input_purpose(gtk::InputPurpose::Phone);
        self.phone_entry.set_halign(gtk::Align::Center);
        self.phone_entry.set_width_chars(20);
        self.phone_entry.add_css_class("title-3");
        content.append(&self.phone_entry.clone());

        // Continue button - disabled until we're in WaitPhoneNumber state
        self.phone_button.add_css_class("suggested-action");
        self.phone_button.add_css_class("pill");
        self.phone_button.set_halign(gtk::Align::Center);
        self.phone_button.set_margin_top(12);
        self.phone_button.set_sensitive(false); // Start disabled

        let lw = Rc::clone(self);
        let phone_entry = self.phone_entry.clone();
        let phone_button = self.phone_button.clone();
        self.phone_button.connect_clicked(move |_| {
            let phone = phone_entry.text().to_string();
            if phone.is_empty() {
                return;
            }
            phone_button.set_sensitive(false);
            lw.service.send_phone_number(&phone);
        });

        // Enter key submits
        let btn_clone = self.phone_button.clone();
        self.phone_entry.connect_activate(move |_| {
            btn_clone.emit_clicked();
        });

        content.append(&self.phone_button);

        toolbar_view.set_content(Some(&content));

        adw::NavigationPage::builder()
            .title("Phone")
            .tag("phone")
            .child(&toolbar_view)
            .build()
    }

    fn build_code_page(self: &Rc<Self>) -> adw::NavigationPage {
        let toolbar_view = adw::ToolbarView::new();

        let header = adw::HeaderBar::new();
        toolbar_view.add_top_bar(&header);

        let content = gtk::Box::new(gtk::Orientation::Vertical, 24);
        content.set_margin_start(24);
        content.set_margin_end(24);
        content.set_margin_top(48);
        content.set_margin_bottom(24);
        content.set_valign(gtk::Align::Center);

        // Icon
        let icon = gtk::Image::from_icon_name("dialog-password-symbolic");
        icon.set_pixel_size(64);
        icon.add_css_class("dim-label");
        content.append(&icon);

        // Title
        let title = gtk::Label::new(Some("Verification Code"));
        title.add_css_class("title-1");
        content.append(&title);

        // Subtitle
        let subtitle = gtk::Label::new(Some("We've sent a code to your phone.\nPlease enter it below."));
        subtitle.add_css_class("dim-label");
        subtitle.set_justify(gtk::Justification::Center);
        content.append(&subtitle);

        // Code entry
        self.code_entry.set_placeholder_text(Some("12345"));
        self.code_entry.set_input_purpose(gtk::InputPurpose::Pin);
        self.code_entry.set_halign(gtk::Align::Center);
        self.code_entry.set_width_chars(10);
        self.code_entry.set_max_length(10);
        self.code_entry.add_css_class("title-2");
        content.append(&self.code_entry.clone());

        // Continue button
        self.code_button.add_css_class("suggested-action");
        self.code_button.add_css_class("pill");
        self.code_button.set_halign(gtk::Align::Center);
        self.code_button.set_margin_top(12);

        let lw = Rc::clone(self);
        let code_entry = self.code_entry.clone();
        let code_button = self.code_button.clone();
        self.code_button.connect_clicked(move |_| {
            let code = code_entry.text().to_string();
            if code.is_empty() {
                return;
            }
            code_button.set_sensitive(false);
            lw.service.send_code(&code);
        });

        // Enter key submits
        let btn_clone = self.code_button.clone();
        self.code_entry.connect_activate(move |_| {
            btn_clone.emit_clicked();
        });

        content.append(&self.code_button);

        toolbar_view.set_content(Some(&content));

        adw::NavigationPage::builder()
            .title("Code")
            .tag("code")
            .child(&toolbar_view)
            .build()
    }

    fn build_password_page(self: &Rc<Self>) -> adw::NavigationPage {
        let toolbar_view = adw::ToolbarView::new();

        let header = adw::HeaderBar::new();
        toolbar_view.add_top_bar(&header);

        let content = gtk::Box::new(gtk::Orientation::Vertical, 24);
        content.set_margin_start(24);
        content.set_margin_end(24);
        content.set_margin_top(48);
        content.set_margin_bottom(24);
        content.set_valign(gtk::Align::Center);

        // Icon
        let icon = gtk::Image::from_icon_name("system-lock-screen-symbolic");
        icon.set_pixel_size(64);
        icon.add_css_class("dim-label");
        content.append(&icon);

        // Title
        let title = gtk::Label::new(Some("Two-Factor Authentication"));
        title.add_css_class("title-1");
        content.append(&title);

        // Subtitle (will show password hint)
        let subtitle = gtk::Label::new(Some("Your account is protected with\na cloud password."));
        subtitle.add_css_class("dim-label");
        subtitle.set_justify(gtk::Justification::Center);
        content.append(&subtitle);

        // Password entry
        self.password_entry.set_placeholder_text(Some("Password"));
        self.password_entry.set_halign(gtk::Align::Center);
        self.password_entry.set_show_peek_icon(true);
        content.append(&self.password_entry.clone());

        // Continue button
        self.password_button.add_css_class("suggested-action");
        self.password_button.add_css_class("pill");
        self.password_button.set_halign(gtk::Align::Center);
        self.password_button.set_margin_top(12);

        let lw = Rc::clone(self);
        let password_entry = self.password_entry.clone();
        let password_button = self.password_button.clone();
        self.password_button.connect_clicked(move |_| {
            let password = password_entry.text().to_string();
            if password.is_empty() {
                return;
            }
            password_button.set_sensitive(false);
            lw.service.send_password(&password);
        });

        // Enter key submits
        let btn_clone = self.password_button.clone();
        self.password_entry.connect_activate(move |_| {
            btn_clone.emit_clicked();
        });

        content.append(&self.password_button);

        toolbar_view.set_content(Some(&content));

        adw::NavigationPage::builder()
            .title("Password")
            .tag("password")
            .child(&toolbar_view)
            .build()
    }

    fn handle_auth_state(&self, state: AuthState) {
        match state {
            AuthState::WaitPhoneNumber => {
                // Enable phone button now that we're ready
                self.phone_button.set_sensitive(true);
                // Stay on or go to phone page
                if self.nav_view.visible_page().map(|p| p.tag().map(|t| t.as_str() != "phone").unwrap_or(true)).unwrap_or(true) {
                    self.nav_view.pop_to_tag("phone");
                }
            }
            AuthState::WaitCode { .. } => {
                // Go to code page
                self.code_entry.set_text("");
                self.code_button.set_sensitive(true);
                self.nav_view.push_by_tag("code");
                self.code_entry.grab_focus();
            }
            AuthState::WaitPassword { hint } => {
                // Go to password page
                self.password_entry.set_text("");
                self.password_button.set_sensitive(true);
                if !hint.is_empty() {
                    // Could update subtitle with hint
                }
                self.nav_view.push_by_tag("password");
                self.password_entry.grab_focus();
            }
            AuthState::Ready => {
                // Login complete!
                if let Some(callback) = self.on_complete.borrow().as_ref() {
                    callback();
                }
                self.close();
            }
            AuthState::Closed => {
                self.close();
            }
            _ => {}
        }
    }
}
