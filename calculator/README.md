# Zohara Calculator

GTK4 and libadwaita, in the shared Zohara look. Type or click; the answer shows while you type.

* **Exact.** Fractions stay fractions: 0.1 + 0.2 is 0.3, and 1 ÷ 3 = and then × 3 is 1, also from the history and after a restart.
* **`%` as on a pocket calculator.** 200 + 10% is 220; 50% × 80 is 40.
* **History** (Ctrl+H), kept in `~/.local/share/zohara-calculator/history.json`, the last 500. Click a result to use it; right-click for more.
* **Your number format.** The decimal and grouping signs come from the system's language.

## Where things are

| Crate | What |
|---|---|
| `../calc-engine` | `value.rs` numbers, `expr.rs` the parser, `state.rs` what every key does. No GTK: test here first |
| `../ui` | The theme, header bar, keys and history list, for every Zohara app |
| `src` | The window (`window.rs`), the history file and the number format |

Answers have at most 15 digits; results past 16 whole digits become `1.5e20`. Roots and π have no exact fraction and are ordinary
floating-point numbers. Results over about 30 000 digits are refused, so `9^9^9` can't freeze the app.

## Next

1. Scientific: sin, cos, tan and their inverses with degrees or radians, log, ln, memory.
2. Programmer: hex, binary, 8 to 64 bits. This needs an engine of its own for numbers that wrap.
3. Units, then currency.

A mode switcher comes with the second mode.
