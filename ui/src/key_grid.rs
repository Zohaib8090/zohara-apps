use crate::header_bar::name;
use gtk::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
    /// Digits and the like.
    Plain,
    /// Functions and brackets: quieter.
    Quiet,
    /// Operators, in the accent colour.
    Accent,
    /// The one key that finishes the job, filled. At most one in a grid.
    Primary,
}

#[derive(Debug, Clone, Copy)]
pub struct Key<T: 'static> {
    pub label: &'static str,
    /// What a screen reader says; "×" alone is read in many ways.
    pub spoken: &'static str,
    pub kind: KeyKind,
    /// Handed to the grid's `pressed` function.
    pub id: T,
}

/// Keys of equal size that fill the space they get.
pub struct KeyGrid {
    grid: gtk::Grid,
}

impl KeyGrid {
    pub fn new<T: Copy + 'static>(rows: &'static [&'static [Key<T>]], pressed: impl Fn(T) + Clone + 'static) -> Self {
        let grid = gtk::Grid::builder().row_homogeneous(true).column_homogeneous(true).hexpand(true).vexpand(true).build();
        grid.add_css_class("z-keys");
        for (y, row) in rows.iter().enumerate() {
            for (x, key) in row.iter().enumerate() {
                let button = gtk::Button::builder().hexpand(true).vexpand(true).focus_on_click(false).build();
                if let Some(icon) = key.label.strip_prefix("icon:") {
                    button.set_icon_name(icon);
                } else {
                    button.set_label(key.label);
                }
                button.add_css_class("z-key");
                button.add_css_class(match key.kind {
                    KeyKind::Plain => "plain",
                    KeyKind::Quiet => "quiet",
                    KeyKind::Accent => "operator",
                    KeyKind::Primary => "primary",
                });
                name(&button, key.spoken);
                let (pressed, id) = (pressed.clone(), key.id);
                button.connect_clicked(move |_| pressed(id));
                grid.attach(&button, x as i32, y as i32, 1, 1);
            }
        }
        Self { grid }
    }

    pub fn widget(&self) -> &gtk::Grid {
        &self.grid
    }
}
