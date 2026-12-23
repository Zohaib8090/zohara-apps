use gtk::prelude::*;
use gtk::{gio, glib};
use libadwaita as adw;

/// The bar at the top of every Zohara app: buttons at the start, the title, the main menu at the end.
#[derive(Clone)]
pub struct HeaderBar {
    bar: adw::HeaderBar,
}

impl HeaderBar {
    pub fn new(title: &str) -> Self {
        let bar = adw::HeaderBar::new();
        bar.set_title_widget(Some(&adw::WindowTitle::new(title, "")));
        bar.add_css_class("z-header");
        Self { bar }
    }

    pub fn add_start(&self, child: &impl IsA<gtk::Widget>) {
        self.bar.pack_start(child);
    }

    pub fn add_end(&self, child: &impl IsA<gtk::Widget>) {
        self.bar.pack_end(child);
    }

    /// The main menu, opened with its button or F10.
    pub fn set_menu(&self, menu: &gio::MenuModel) {
        let button = gtk::MenuButton::builder()
            .icon_name("open-menu-symbolic")
            .menu_model(menu)
            .primary(true)
            .tooltip_text("Main menu")
            .build();
        name(&button, "Main menu");
        self.bar.pack_end(&button);
    }

    pub fn widget(&self) -> &adw::HeaderBar {
        &self.bar
    }
}

/// A flat button with a symbolic icon. `label` is its tooltip and what a screen reader says.
pub fn icon_button(icon: &str, label: &str) -> gtk::Button {
    let button = gtk::Button::builder().icon_name(icon).tooltip_text(label).build();
    button.add_css_class("flat");
    name(&button, label);
    button
}

pub(crate) fn name(widget: &impl IsA<gtk::Accessible>, label: &str) {
    widget.update_property(&[gtk::accessible::Property::Label(&glib::GString::from(label))]);
}
