mod application;
mod chat_info_dialog;
mod chat_row;
mod chat_view;
mod delete_dialog;
mod forward_dialog;
mod login;
mod lottie_renderer;
mod message_row;
mod new_chat_dialog;
mod photo_send_dialog;
mod media_viewer;
mod settings_window;
mod state;
mod sticker_picker;
mod tdlib;
mod telegram;
mod window;

use application::YamApplication;
use gtk::prelude::*;

const APP_ID: &str = "dev.myyc.yam";

fn main() -> gtk::glib::ExitCode {
    let app = YamApplication::new(APP_ID);
    app.run()
}
