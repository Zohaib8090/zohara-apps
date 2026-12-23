//! The look and the shared parts of Zohara's GTK apps. See README.md.

mod entry_list;
mod header_bar;
mod key_grid;
pub mod theme;

pub use entry_list::{Entry, EntryList};
pub use header_bar::{icon_button, HeaderBar};
pub use key_grid::{Key, KeyGrid, KeyKind};

/// Call once, when the application starts (`connect_startup`).
pub fn init() {
    libadwaita::init().expect("GTK could not start");
    let display = gtk::gdk::Display::default().expect("no display");
    let provider = gtk::CssProvider::new();
    provider.load_from_string(include_str!("style.css"));
    gtk::style_context_add_provider_for_display(&display, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    theme::apply(&display);
}
