# zohara-ui

What Zohara's GTK apps share, so each app doesn't build its own. `calculator` is the first app on it.

```rust
app.connect_startup(|_| zohara_ui::init());           // once: the OS theme and the shared styles
let bar = zohara_ui::HeaderBar::new("Calculator");    // the bar every app has
bar.add_start(&history_button);
bar.set_menu(&menu);
```

| Part | What it does |
|---|---|
| `init()` | Reads the theme chosen in Settings > Personalization (`~/.config/zohara/theme.json`), and follows it while the app is open |
| `HeaderBar` | The title bar: buttons at the start, the main menu at the end |
| `icon_button()` | A flat button with a symbolic icon, a tooltip and a name for screen readers |
| `KeyGrid` | A grid of keys made from a table; every key must have a spoken name |
| `EntryList` | A list of past entries, newest first, with a right-click menu and a message when it is empty |

## Rules

* Design: [UI-REDESIGN.md](https://github.com/Zohaib8090/zohara-settings/blob/main/docs/UI-REDESIGN.md). Flat fills, one accent colour, symbolic
  icons, no gradients, blur or emoji.
* An app never writes a colour. It uses the style classes in `src/style.css` or libadwaita's variables.
* A part belongs here once a second app needs it, or when every app must look the same (the header bar). The rest stays in its app.
* The colours in `src/theme.rs` follow the same rules as `zohara-settings/src/theme.rs`. Change both together, until Settings uses this crate.

Zohara Terminal's window is drawn with egui, not GTK, so it can't use these widgets. `theme::Palette` has no GTK in it and could be shared with it.
