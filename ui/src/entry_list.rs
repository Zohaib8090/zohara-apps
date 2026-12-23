use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use std::rc::Rc;

/// One line of an [`EntryList`]: small text above, the main text below.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub detail: String,
    pub text: String,
}

type RowMenu = Rc<dyn Fn(usize) -> gio::Menu>;

/// Past entries, newest first. A click uses an entry; the other mouse button, a long press or the Menu key opens its
/// menu. Entries are counted from the newest, starting at 0.
#[derive(Clone)]
pub struct EntryList {
    stack: gtk::Stack,
    list: gtk::ListBox,
}

impl EntryList {
    pub fn new(empty_message: &str, menu: impl Fn(usize) -> gio::Menu + 'static) -> Self {
        let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).build();
        list.add_css_class("z-entries");
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&list)
            .build();
        let message = gtk::Label::builder().label(empty_message).wrap(true).justify(gtk::Justification::Center).build();
        message.add_css_class("z-empty");
        let stack = gtk::Stack::new();
        stack.add_named(&message, Some("empty"));
        stack.add_named(&scroller, Some("list"));

        let menu: RowMenu = Rc::new(menu);
        let click = gtk::GestureClick::builder().button(gdk::BUTTON_SECONDARY).build();
        let (l, m) = (list.clone(), menu.clone());
        click.connect_pressed(move |_, _, x, y| open_menu(&l, l.row_at_y(y as i32), &m, Some((x, y))));
        list.add_controller(click);
        let press = gtk::GestureLongPress::builder().touch_only(true).build();
        let (l, m) = (list.clone(), menu.clone());
        press.connect_pressed(move |_, x, y| open_menu(&l, l.row_at_y(y as i32), &m, Some((x, y))));
        list.add_controller(press);
        let keys = gtk::EventControllerKey::new();
        let l = list.clone();
        keys.connect_key_pressed(move |_, key, _, state| {
            let wants_menu =
                key == gdk::Key::Menu || (key == gdk::Key::F10 && state.contains(gdk::ModifierType::SHIFT_MASK));
            if !wants_menu {
                return glib::Propagation::Proceed;
            }
            open_menu(&l, l.focus_child().and_downcast::<gtk::ListBoxRow>(), &menu, None);
            glib::Propagation::Stop
        });
        list.add_controller(keys);
        Self { stack, list }
    }

    pub fn connect_used(&self, used: impl Fn(usize) + 'static) {
        self.list.connect_row_activated(move |_, row| used(row.index() as usize));
    }

    pub fn add_newest(&self, entry: &Entry) {
        let detail = gtk::Label::builder().label(&entry.detail).xalign(1.0).wrap(true).build();
        detail.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        detail.add_css_class("detail");
        let text = gtk::Label::builder().label(&entry.text).xalign(1.0).wrap(true).build();
        text.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        text.add_css_class("text");
        let content = gtk::Box::new(gtk::Orientation::Vertical, 2);
        content.append(&detail);
        content.append(&text);
        self.list.prepend(&gtk::ListBoxRow::builder().child(&content).build());
        self.stack.set_visible_child_name("list");
    }

    pub fn remove(&self, index: usize) {
        if let Some(row) = self.list.row_at_index(index as i32) {
            self.list.remove(&row);
        }
        if self.list.first_child().is_none() {
            self.stack.set_visible_child_name("empty");
        }
    }

    pub fn clear(&self) {
        self.list.remove_all();
        self.stack.set_visible_child_name("empty");
    }

    pub fn widget(&self) -> &gtk::Stack {
        &self.stack
    }
}

fn open_menu(list: &gtk::ListBox, row: Option<gtk::ListBoxRow>, menu: &RowMenu, at: Option<(f64, f64)>) {
    let Some(row) = row else { return };
    let popover = gtk::PopoverMenu::from_model(Some(&menu(row.index() as usize)));
    popover.set_parent(list);
    popover.set_has_arrow(false);
    popover.set_halign(gtk::Align::Start);
    let bounds = row.compute_bounds(list);
    let (x, y) = at.unwrap_or_else(|| bounds.map_or((0.0, 0.0), |b| (b.x() as f64 + 12.0, (b.y() + b.height()) as f64)));
    popover.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
    // Take it away once the chosen action has run.
    popover.connect_closed(|p| {
        let p = p.clone();
        glib::idle_add_local_once(move || p.unparent());
    });
    popover.popup();
}
