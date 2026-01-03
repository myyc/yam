use adw::prelude::*;
use adw::subclass::prelude::*;
use gtk::{gio, glib};
use std::cell::RefCell;
use std::rc::Rc;

use crate::login::LoginWindow;
use crate::telegram::{AuthState, TelegramService};
use crate::window::YamWindow;

mod imp {
    use super::*;

    pub struct YamApplication {
        pub service: RefCell<Option<Rc<TelegramService>>>,
    }

    impl Default for YamApplication {
        fn default() -> Self {
            Self {
                service: RefCell::new(None),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for YamApplication {
        const NAME: &'static str = "YamApplication";
        type Type = super::YamApplication;
        type ParentType = adw::Application;
    }

    impl ObjectImpl for YamApplication {}

    impl ApplicationImpl for YamApplication {
        fn activate(&self) {
            self.parent_activate();
            let app = self.obj();

            // Load CSS
            let css_provider = gtk::CssProvider::new();
            css_provider.load_from_string(include_str!("style.css"));
            gtk::style_context_add_provider_for_display(
                &gtk::gdk::Display::default().expect("Could not get default display"),
                &css_provider,
                gtk::STYLE_PROVIDER_PRIORITY_USER,
            );

            // Get API credentials from environment or use defaults for testing
            let api_id: i32 = std::env::var("TELEGRAM_API_ID")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            let api_hash = std::env::var("TELEGRAM_API_HASH")
                .unwrap_or_default();

            if api_id == 0 || api_hash.is_empty() {
                // Show error dialog if no credentials
                app.show_credentials_error();
                return;
            }

            // Set up data directories
            let data_dir = glib::user_data_dir().join("yam");
            let db_dir = data_dir.join("tdlib");
            let files_dir = data_dir.join("files");

            // Create directories if needed
            std::fs::create_dir_all(&db_dir).ok();
            std::fs::create_dir_all(&files_dir).ok();

            // Create Telegram service
            let service = TelegramService::new(
                api_id,
                api_hash,
                db_dir.to_string_lossy().to_string(),
                files_dir.to_string_lossy().to_string(),
            );

            // Start receiving updates
            service.start_receive_loop();

            // Store service reference
            *self.service.borrow_mut() = Some(Rc::clone(&service));

            // Create main window (hidden initially)
            let window = YamWindow::new(app.upcast_ref());

            // Set up keyboard shortcuts
            app.set_accels_for_action("win.focus-search", &["<Control>k"]);
            app.set_accels_for_action("app.quit", &["<Control>q"]);

            // Wait for auth state to determine what to show
            let service_clone = Rc::clone(&service);
            let window_clone = window.clone();
            let login_shown = Rc::new(RefCell::new(false));
            let login_shown_clone = Rc::clone(&login_shown);

            // Connect to auth state changes - this will fire once TDLib tells us the state
            service.connect_auth_state(Box::new(move |state| {
                match state {
                    AuthState::Ready => {
                        // Already logged in - show main window directly
                        service_clone.load_me();  // Load current user profile
                        window_clone.set_service(Rc::clone(&service_clone));
                        window_clone.present();
                    }
                    AuthState::WaitPhoneNumber | AuthState::WaitCode { .. } | AuthState::WaitPassword { .. } => {
                        // Need to authenticate - show login window (only once)
                        if !*login_shown_clone.borrow() {
                            *login_shown_clone.borrow_mut() = true;

                            let login = LoginWindow::new(&window_clone, Rc::clone(&service_clone));

                            let window_for_complete = window_clone.clone();
                            let service_for_complete = Rc::clone(&service_clone);
                            login.connect_complete(Box::new(move || {
                                service_for_complete.load_me();  // Load current user profile
                                window_for_complete.set_service(Rc::clone(&service_for_complete));
                                window_for_complete.present();
                            }));

                            login.present();
                        }
                    }
                    _ => {}
                }
            }));
        }
    }

    impl GtkApplicationImpl for YamApplication {}
    impl AdwApplicationImpl for YamApplication {}
}

glib::wrapper! {
    pub struct YamApplication(ObjectSubclass<imp::YamApplication>)
        @extends adw::Application, gtk::Application, gio::Application,
        @implements gio::ActionGroup, gio::ActionMap;
}

impl YamApplication {
    pub fn new(app_id: &str) -> Self {
        glib::Object::builder()
            .property("application-id", app_id)
            .build()
    }

    fn show_credentials_error(&self) {
        let dialog = adw::AlertDialog::new(
            Some("API Credentials Required"),
            Some("Please set TELEGRAM_API_ID and TELEGRAM_API_HASH environment variables.\n\nGet your credentials at https://my.telegram.org"),
        );
        dialog.add_response("ok", "OK");
        dialog.set_default_response(Some("ok"));

        let app = self.clone();
        dialog.connect_response(None, move |_, _| {
            app.quit();
        });

        if let Some(window) = self.active_window() {
            dialog.present(Some(&window));
        } else {
            // Create a temporary window to show the dialog
            let temp_window = adw::ApplicationWindow::new(self);
            temp_window.set_default_size(400, 300);
            temp_window.present();
            dialog.present(Some(&temp_window));
        }
    }

    /// Gets the Telegram service.
    pub fn service(&self) -> Option<Rc<TelegramService>> {
        self.imp().service.borrow().clone()
    }
}
