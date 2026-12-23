//! Zohara Calculator. The maths and the editing rules are in `zohara-calc-engine`, the shared look in `zohara-ui`; this
//! crate is the window that joins them.

mod history;
mod locale;
mod window;

use gtk::prelude::*;
use libadwaita as adw;

const APP_ID: &str = "os.zohara.Calculator";

fn main() -> gtk::glib::ExitCode {
    let app = adw::Application::builder().application_id(APP_ID).build();
    app.connect_startup(|_| zohara_ui::init());
    app.connect_activate(|app| match app.active_window() {
        Some(window) => window.present(),
        None => window::open(app),
    });
    app.run()
}
