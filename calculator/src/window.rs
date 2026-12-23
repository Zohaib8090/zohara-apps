use crate::history::{History, Item};
use crate::locale;
use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use zohara_calc_engine::{Action, State};
use zohara_ui::{icon_button, Entry, EntryList, HeaderBar, Key, KeyGrid, KeyKind};

#[derive(Debug, Clone, Copy)]
enum KeyId {
    Char(char),
    Decimal,
    Clear,
    Backspace,
    ToggleSign,
    Equals,
}

const fn key(label: &'static str, spoken: &'static str, kind: KeyKind, id: KeyId) -> Key<KeyId> {
    Key { label, spoken, kind, id }
}

const fn digit(label: &'static str, c: char) -> Key<KeyId> {
    key(label, label, KeyKind::Plain, KeyId::Char(c))
}

use KeyKind::{Accent, Plain, Primary, Quiet};
const KEYS: &[&[Key<KeyId>]] = &[
    &[
        key("C", "Clear", Quiet, KeyId::Clear),
        key("(", "Open bracket", Quiet, KeyId::Char('(')),
        key(")", "Close bracket", Quiet, KeyId::Char(')')),
        key("icon:edit-clear-symbolic", "Delete last character", Quiet, KeyId::Backspace),
    ],
    &[
        key("%", "Percent", Quiet, KeyId::Char('%')),
        key("√", "Square root", Quiet, KeyId::Char('√')),
        key("xʸ", "To the power of", Quiet, KeyId::Char('^')),
        key("÷", "Divide by", Accent, KeyId::Char('÷')),
    ],
    &[digit("7", '7'), digit("8", '8'), digit("9", '9'), key("×", "Times", Accent, KeyId::Char('×'))],
    &[digit("4", '4'), digit("5", '5'), digit("6", '6'), key("−", "Minus", Accent, KeyId::Char('−'))],
    &[digit("1", '1'), digit("2", '2'), digit("3", '3'), key("+", "Plus", Accent, KeyId::Char('+'))],
    &[
        key("±", "Change sign", Plain, KeyId::ToggleSign),
        digit("0", '0'),
        key(".", "Decimal point", Plain, KeyId::Decimal),
        key("=", "Equals", Primary, KeyId::Equals),
    ],
];
const KEYS_COMMA: &[&[Key<KeyId>]] = &[
    KEYS[0],
    KEYS[1],
    KEYS[2],
    KEYS[3],
    KEYS[4],
    &[KEYS[5][0], KEYS[5][1], key(",", "Decimal comma", Plain, KeyId::Decimal), KEYS[5][3]],
];

struct Calculator {
    state: RefCell<State>,
    history: Rc<RefCell<History>>,
    window: adw::ApplicationWindow,
    toasts: adw::ToastOverlay,
    last_toast: RefCell<Option<adw::Toast>>,
    split: adw::OverlaySplitView,
    above: gtk::Label,
    line: gtk::Text,
    below: gtk::Label,
    list: EntryList,
    /// True while the window writes to the line itself, so that isn't taken for the user typing.
    showing: Cell<bool>,
}

pub fn open(app: &adw::Application) {
    let provider = gtk::CssProvider::new();
    provider.load_from_string(include_str!("style.css"));
    if let Some(display) = gdk::Display::default() {
        gtk::style_context_add_provider_for_display(&display, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }

    let style = locale::number_style();
    let mut state = State::new(style);
    let file = glib::user_data_dir().join("zohara-calculator").join("history.json");
    let history = Rc::new(RefCell::new(History::load(file)));
    let h = history.clone();
    let list = EntryList::new("Finished calculations are kept here", move |index| {
        let is_fraction = h.borrow().nth_newest(index).and_then(Item::full_value).is_some_and(|v| v.fraction().is_some());
        row_menu(index, is_fraction)
    });
    for item in history.borrow().oldest_first() {
        if let Some(value) = item.full_value() {
            state.remember(&item.result, &value);
        }
        list.add_newest(&entry(item));
    }

    let muted_line = |class: &str, ellipsize| {
        let label = gtk::Label::builder().xalign(1.0).ellipsize(ellipsize).selectable(false).build();
        label.add_css_class(class);
        label
    };
    let above = muted_line("calc-above", gtk::pango::EllipsizeMode::Start);
    let below = muted_line("calc-below", gtk::pango::EllipsizeMode::End);
    let line = gtk::Text::builder()
        .xalign(1.0)
        .hexpand(true)
        .enable_undo(false)
        .input_hints(gtk::InputHints::NO_EMOJI | gtk::InputHints::NO_SPELLCHECK)
        .max_length(zohara_calc_engine::state::MAX_INPUT as i32)
        .build();
    line.add_css_class("calc-line");
    line.update_property(&[gtk::accessible::Property::Label("Calculation")]);

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Calculator")
        .icon_name("zohara-calculator")
        .default_width(330)
        .default_height(520)
        .width_request(260)
        .height_request(420)
        .build();
    let calc = Rc::new(Calculator {
        state: RefCell::new(state),
        history,
        window: window.clone(),
        toasts: adw::ToastOverlay::new(),
        last_toast: RefCell::new(None),
        split: adw::OverlaySplitView::new(),
        above,
        line,
        below,
        list,
        showing: Cell::new(false),
    });

    calc.build();
    calc.connect_line();
    calc.connect_keys();
    calc.add_actions(app);
    calc.show();
    window.present();
    calc.line.grab_focus();
}

impl Calculator {
    fn build(self: &Rc<Self>) {
        let bar = HeaderBar::new("Calculator");
        let history_button = icon_button("document-open-recent-symbolic", "History (Ctrl+H)");
        history_button.set_action_name(Some("win.history"));
        bar.add_start(&history_button);
        let menu = gio::Menu::new();
        let edit = gio::Menu::new();
        edit.append(Some("Copy result"), Some("win.copy"));
        edit.append(Some("Clear history…"), Some("win.clear-history"));
        menu.append_section(None, &edit);
        let help = gio::Menu::new();
        help.append(Some("Keyboard shortcuts"), Some("win.shortcuts"));
        help.append(Some("About Calculator"), Some("win.about"));
        menu.append_section(None, &help);
        bar.set_menu(menu.upcast_ref());

        let display = gtk::Box::new(gtk::Orientation::Vertical, 0);
        display.add_css_class("calc-display");
        display.append(&self.above);
        display.append(&self.line);
        display.append(&self.below);

        let c = self.clone();
        let comma = self.state.borrow().style().decimal == ',';
        let keys = KeyGrid::new(if comma { KEYS_COMMA } else { KEYS }, move |id| c.press(id));
        for (side, set) in [(8, gtk::Grid::set_margin_start as fn(&gtk::Grid, i32)), (8, gtk::Grid::set_margin_end), (8, gtk::Grid::set_margin_bottom)] {
            set(keys.widget(), side);
        }

        let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        content.append(&display);
        content.append(keys.widget());
        let view = adw::ToolbarView::new();
        view.add_top_bar(bar.widget());
        view.set_content(Some(&content));

        // A bar of its own, so the window buttons move there when the history is open beside the keys.
        let side_bar = HeaderBar::new("History");
        let back = icon_button("go-previous-symbolic", "Back to the calculator");
        back.set_action_name(Some("win.history"));
        self.split.bind_property("collapsed", &back, "visible").sync_create().build();
        side_bar.add_start(&back);
        let side = adw::ToolbarView::new();
        side.add_top_bar(side_bar.widget());
        side.set_content(Some(self.list.widget()));

        self.split.set_content(Some(&view));
        self.split.set_sidebar(Some(&side));
        self.split.set_sidebar_position(gtk::PackType::End);
        self.split.set_min_sidebar_width(260.0);
        self.split.set_max_sidebar_width(320.0);
        self.split.set_sidebar_width_fraction(0.42);
        self.split.set_show_sidebar(false);
        // Without this, making the window wider would open the history by itself.
        self.split.set_pin_sidebar(true);
        self.toasts.set_child(Some(&self.split));
        self.window.set_content(Some(&self.toasts));

        // Too narrow for both: the history slides over the keys.
        let narrow = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
            adw::BreakpointConditionLengthType::MaxWidth,
            560.0,
            adw::LengthUnit::Sp,
        ));
        narrow.add_setter(&self.split, "collapsed", Some(&true.to_value()));
        self.window.add_breakpoint(narrow);

        let c = self.clone();
        self.list.connect_used(move |index| c.use_from_history(index));
    }

    fn press(&self, id: KeyId) {
        let action = match id {
            KeyId::Char(c) => Action::Key(c),
            KeyId::Decimal => Action::Key(self.state.borrow().style().decimal),
            KeyId::Clear => Action::Clear,
            KeyId::Backspace => Action::Backspace,
            KeyId::ToggleSign => Action::ToggleSign,
            KeyId::Equals => Action::Equals,
        };
        self.dispatch(action);
    }

    fn dispatch(&self, action: Action) {
        let selection = self.line.selection_bounds().map(|(a, b)| a as usize..b as usize);
        let done = self.state.borrow_mut().dispatch(action, selection);
        if let Some(done) = done {
            let dropped_oldest = self.history.borrow_mut().add(&done);
            self.list.add_newest(&Entry { detail: done.expression, text: done.result });
            if dropped_oldest {
                self.list.remove(self.history.borrow().len());
            }
        }
        self.show();
    }

    fn show(&self) {
        let state = self.state.borrow();
        self.showing.set(true);
        let text = state.text();
        if self.line.text() != text {
            self.line.set_text(&text);
        }
        self.line.set_position(state.cursor() as i32);
        self.showing.set(false);
        if !self.line.has_focus() {
            self.line.grab_focus_without_selecting();
        }

        let length = text.chars().count();
        for (class, on) in [("medium", (12..=17).contains(&length)), ("small", length > 17)] {
            if on {
                self.line.add_css_class(class);
            } else {
                self.line.remove_css_class(class);
            }
        }
        self.above.set_label(&if state.above().is_empty() { String::new() } else { format!("{} =", state.above()) });
        match state.error() {
            Some(error) => {
                self.below.add_css_class("error");
                self.below.set_label(&error.to_string());
                self.below.update_property(&[gtk::accessible::Property::Label(&error.to_string())]);
            }
            None => {
                self.below.remove_css_class("error");
                let preview = state.preview().map(|p| format!("= {p}")).unwrap_or_default();
                self.below.set_label(&preview);
                self.below.reset_property(gtk::AccessibleProperty::Label);
            }
        }
    }

    /// Changes the text box makes by itself: cut, Delete, clicking to move the cursor, input methods.
    fn connect_line(self: &Rc<Self>) {
        let c = self.clone();
        self.line.connect_changed(move |line| {
            if !c.showing.get() {
                // The cursor is only right once the text box is done with the change.
                let (c, line) = (c.clone(), line.clone());
                glib::idle_add_local_once(move || {
                    c.state.borrow_mut().edited(&line.text(), line.position() as usize);
                    c.show();
                });
            }
        });
        let c = self.clone();
        self.line.connect_cursor_position_notify(move |line| {
            if !c.showing.get() {
                if let Ok(mut state) = c.state.try_borrow_mut() {
                    if line.text() == state.text() {
                        state.move_cursor(line.position() as usize);
                    }
                }
            }
        });
        // Paste goes through our own cleaning, from the keyboard and from the right-click menu.
        let c = self.clone();
        self.line.connect_paste_clipboard(move |line| {
            line.stop_signal_emission_by_name("paste-clipboard");
            let c = c.clone();
            glib::spawn_future_local(async move {
                if let Ok(Some(text)) = c.window.clipboard().read_text_future().await {
                    let before = c.state.borrow().text();
                    c.dispatch(Action::Paste(text.to_string()));
                    if c.state.borrow().text() == before && text.len() > before.len() {
                        c.tell("That is too long to paste");
                    }
                }
            });
        });
    }

    /// Typing works wherever the focus is, except in the history list, which needs Enter and the arrows itself.
    fn connect_keys(self: &Rc<Self>) {
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let c = self.clone();
        keys.connect_key_pressed(move |_, key, _, state| {
            use gdk::{Key as K, ModifierType as M};
            if state.intersects(M::CONTROL_MASK | M::ALT_MASK | M::SUPER_MASK) || c.window.visible_dialog().is_some() {
                return glib::Propagation::Proceed;
            }
            let on_line = c.line.has_focus();
            let action = match key {
                K::Return | K::KP_Enter | K::ISO_Enter if on_line => Action::Equals,
                K::BackSpace => Action::Backspace,
                K::Escape if c.split.shows_sidebar() && c.split.is_collapsed() => {
                    c.split.set_show_sidebar(false);
                    return glib::Propagation::Stop;
                }
                K::Escape => Action::Clear,
                K::Up if on_line && c.state.borrow().text().is_empty() => match c.history.borrow().nth_newest(0) {
                    Some(item) => Action::Load(item.expression.clone()),
                    None => return glib::Propagation::Stop,
                },
                K::KP_Decimal | K::KP_Separator => Action::Key(c.state.borrow().style().decimal),
                _ => match key.to_unicode() {
                    Some('=') => Action::Equals,
                    // Some keyboards have only the other sign within reach.
                    Some('.') if c.state.borrow().style().decimal == ',' => Action::Key(','),
                    Some(ch) if ch.is_ascii_digit() || "+-−*×/÷^%!()√π.,".contains(ch) || ch == c.state.borrow().style().group => Action::Key(ch),
                    // Letters are not part of any calculation yet; keep them out of the line.
                    Some(ch) if !ch.is_control() && !(ch == ' ' && !on_line) => return glib::Propagation::Stop,
                    _ => return glib::Propagation::Proceed,
                },
            };
            c.dispatch(action);
            glib::Propagation::Stop
        });
        self.window.add_controller(keys);
    }

    fn add_actions(self: &Rc<Self>, app: &adw::Application) {
        self.action("history", app, &["<Ctrl>h"], |c| c.split.set_show_sidebar(!c.split.shows_sidebar()));
        self.action("undo", app, &["<Ctrl>z"], |c| c.dispatch(Action::Undo));
        self.action("redo", app, &["<Ctrl><Shift>z", "<Ctrl>y"], |c| c.dispatch(Action::Redo));
        self.action("copy", app, &["<Ctrl>c"], |c| c.copy());
        self.action("clear-history", app, &[], |c| c.ask_to_clear_history());
        self.action("shortcuts", app, &["<Ctrl>question"], |c| c.show_shortcuts());
        self.action("about", app, &[], |c| c.show_about());
        self.action("close", app, &["<Ctrl>w", "<Ctrl>q"], |c| c.window.close());

        self.row_action("row-copy", |c, item, _| c.copy_text(&item.result));
        self.row_action("row-copy-fraction", |c, item, _| {
            if let Some(fraction) = item.full_value().and_then(|v| v.fraction()) {
                c.copy_text(&fraction);
            }
        });
        self.row_action("row-copy-calculation", |c, item, _| c.copy_text(&format!("{} = {}", item.expression, item.result)));
        self.row_action("row-edit", |c, item, _| {
            c.close_narrow_history();
            c.dispatch(Action::Load(item.expression.clone()));
        });
        self.row_action("row-delete", |c, _, index| {
            c.history.borrow_mut().remove_nth_newest(index);
            c.list.remove(index);
        });
    }

    fn action(self: &Rc<Self>, name: &str, app: &adw::Application, keys: &[&str], run: impl Fn(&Rc<Self>) + 'static) {
        let action = gio::SimpleAction::new(name, None);
        let c = self.clone();
        action.connect_activate(move |_, _| run(&c));
        self.window.add_action(&action);
        app.set_accels_for_action(&format!("win.{name}"), keys);
    }

    /// An action on one line of the history, which is counted from the newest.
    fn row_action(self: &Rc<Self>, name: &str, run: impl Fn(&Rc<Self>, &Item, usize) + 'static) {
        let action = gio::SimpleAction::new(name, Some(glib::VariantTy::UINT32));
        let c = self.clone();
        action.connect_activate(move |_, index| {
            let index = index.and_then(|v| v.get::<u32>()).unwrap_or(u32::MAX) as usize;
            let item = c.history.borrow().nth_newest(index).cloned();
            if let Some(item) = item {
                run(&c, &item, index);
            }
        });
        self.window.add_action(&action);
    }

    fn use_from_history(&self, index: usize) {
        let result = self.history.borrow().nth_newest(index).map(|i| i.result.clone());
        if let Some(result) = result {
            self.close_narrow_history();
            self.dispatch(Action::InsertResult(result));
        }
    }

    fn close_narrow_history(&self) {
        if self.split.is_collapsed() {
            self.split.set_show_sidebar(false);
        }
    }

    /// The selected part, or else the answer.
    fn copy(&self) {
        let state = self.state.borrow();
        let text = match self.line.selection_bounds() {
            Some((a, b)) => state.text().chars().skip(a as usize).take((b - a) as usize).collect(),
            None => state.preview().unwrap_or_else(|| state.text()),
        };
        if !text.is_empty() {
            self.copy_text(&text);
        }
    }

    fn copy_text(&self, text: &str) {
        self.window.clipboard().set_text(text);
        self.tell("Copied");
    }

    /// Below the line, where nothing is covered; over the history when that hides the line.
    fn tell(&self, text: &str) {
        if !(self.split.is_collapsed() && self.split.shows_sidebar()) {
            self.below.remove_css_class("error");
            return self.below.set_label(text);
        }
        let toast = adw::Toast::builder().title(text).timeout(2).build();
        // Take the last one away first, or a few copies in a row would queue up.
        if let Some(last) = self.last_toast.replace(Some(toast.clone())) {
            last.dismiss();
        }
        self.toasts.add_toast(toast);
    }

    fn ask_to_clear_history(self: &Rc<Self>) {
        if self.history.borrow().len() == 0 {
            return self.tell("The history is empty");
        }
        let dialog = adw::AlertDialog::new(Some("Clear the history?"), Some("All finished calculations are deleted."));
        dialog.add_responses(&[("cancel", "Cancel"), ("clear", "Clear")]);
        dialog.set_response_appearance("clear", adw::ResponseAppearance::Destructive);
        dialog.set_close_response("cancel");
        let c = self.clone();
        dialog.connect_response(Some("clear"), move |_, _| {
            c.history.borrow_mut().clear();
            c.list.clear();
        });
        dialog.present(Some(&self.window));
    }

    fn show_shortcuts(&self) {
        let group = adw::PreferencesGroup::new();
        for (what, keys) in [
            ("Work it out", "Enter  or  ="),
            ("Clear", "Esc"),
            ("Previous calculation", "↑ on an empty line"),
            ("Show the history", "Ctrl+H"),
            ("Copy the result", "Ctrl+C"),
            ("Undo", "Ctrl+Z"),
            ("Redo", "Ctrl+Shift+Z"),
            ("Close", "Ctrl+W"),
        ] {
            let row = adw::ActionRow::builder().title(what).build();
            let label = gtk::Label::new(Some(keys));
            label.add_css_class("dim-label");
            row.add_suffix(&label);
            group.add(&row);
        }
        let page = adw::PreferencesPage::new();
        page.add(&group);
        let view = adw::ToolbarView::new();
        view.add_top_bar(&adw::HeaderBar::new());
        view.set_content(Some(&page));
        let dialog = adw::Dialog::builder()
            .title("Keyboard shortcuts")
            .content_width(400)
            .content_height(520)
            .child(&view)
            .build();
        dialog.present(Some(&self.window));
    }

    fn show_about(&self) {
        let about = adw::AboutDialog::builder()
            .application_name("Calculator")
            .application_icon("zohara-calculator")
            .developer_name("Zohara OS")
            .version(env!("CARGO_PKG_VERSION"))
            .website("https://github.com/Zohaib8090/zohara-apps")
            .issue_url("https://github.com/Zohaib8090/zohara-apps/issues")
            .license_type(gtk::License::Gpl30)
            .build();
        about.present(Some(&self.window));
    }
}

fn entry(item: &Item) -> Entry {
    Entry { detail: item.expression.clone(), text: item.result.clone() }
}

fn row_menu(index: usize, is_fraction: bool) -> gio::Menu {
    let menu = gio::Menu::new();
    for (label, action) in [
        ("Copy result", "row-copy"),
        ("Copy as fraction", "row-copy-fraction"),
        ("Copy calculation", "row-copy-calculation"),
        ("Change calculation", "row-edit"),
        ("Delete", "row-delete"),
    ] {
        if action == "row-copy-fraction" && !is_fraction {
            continue;
        }
        menu.append(Some(label), Some(&format!("win.{action}(uint32 {index})")));
    }
    menu
}
