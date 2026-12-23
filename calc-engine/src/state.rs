//! What each key does. The window sends an [`Action`] and shows what comes out; every editing rule is here and tested.

use crate::expr::{evaluate, is_calculation, number_end, plain_number};
use crate::value::{NumberStyle, Value};
use crate::CalcError;
use std::collections::HashMap;
use std::ops::Range;

const MAX_UNDO: usize = 200;
/// The most text the line takes, so a stray paste can't fill it.
pub const MAX_INPUT: usize = 400;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// A typed or pressed character: a digit, a sign, a bracket.
    Key(char),
    Backspace,
    Clear,
    ToggleSign,
    Paste(String),
    /// A result from the history, put in at the cursor.
    InsertResult(String),
    /// Replaces the whole line, to change an earlier calculation.
    Load(String),
    Equals,
    Undo,
    Redo,
}

/// A finished calculation, for the history.
#[derive(Debug, Clone, PartialEq)]
pub struct Calculation {
    pub expression: String,
    pub result: String,
    pub value: Value,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Line {
    text: Vec<char>,
    cursor: usize,
    /// The line holds an answer that was not touched yet: a digit starts over, a sign carries on from it.
    answered: bool,
    /// The calculation the answer came from.
    above: String,
}

#[derive(Debug, Default)]
pub struct State {
    style: NumberStyle,
    line: Line,
    error: Option<CalcError>,
    undo: Vec<Line>,
    redo: Vec<Line>,
    /// Full values behind rounded results, by the digits shown.
    known: HashMap<String, Value>,
}

impl State {
    pub fn new(style: NumberStyle) -> Self {
        Self { style, ..Self::default() }
    }

    pub fn text(&self) -> String {
        self.line.text.iter().collect()
    }

    pub fn cursor(&self) -> usize {
        self.line.cursor
    }

    /// The small line above: what the shown answer was worked out from.
    pub fn above(&self) -> &str {
        &self.line.above
    }

    pub fn error(&self) -> Option<CalcError> {
        self.error
    }

    pub fn style(&self) -> NumberStyle {
        self.style
    }

    /// Remembers the full value behind a result the user may use again.
    pub fn remember(&mut self, shown: &str, value: &Value) {
        let plain = plain_number(shown, self.style);
        // The sign is a token of its own, so the number is looked up without it.
        let (plain, value) = match plain.strip_prefix('-') {
            Some(rest) => (rest.to_string(), value.clone().neg()),
            None => (plain, value.clone()),
        };
        if Value::parse_decimal(&plain).ok().as_ref() == Some(&value) {
            return; // nothing was rounded
        }
        self.known.insert(plain, value);
    }

    fn evaluate(&self, text: &str) -> Result<Value, CalcError> {
        evaluate(text, self.style, &|plain| self.known.get(plain).cloned())
    }

    /// The answer so far, while typing. Leaves out signs at the end that wait for a number.
    pub fn preview(&self) -> Option<String> {
        if self.line.answered {
            return None;
        }
        let mut text = self.text();
        while text.ends_with(['+', '−', '×', '÷', '^', '√', '(']) {
            text.pop();
        }
        if !is_calculation(&text, self.style) {
            return None;
        }
        self.evaluate(&text).ok().map(|v| v.display(self.style))
    }

    /// The user moved the cursor, so an answer on the line is now something being edited.
    pub fn move_cursor(&mut self, cursor: usize) {
        if cursor != self.line.cursor {
            self.line.cursor = cursor.min(self.line.text.len());
            self.line.answered = false;
        }
    }

    /// The text box changed the line by itself (cut, delete, an input method).
    pub fn edited(&mut self, text: &str, cursor: usize) {
        if text != self.text() {
            self.change(|s| {
                s.line.text = text.chars().take(MAX_INPUT).collect();
                s.line.answered = false;
                s.line.cursor = cursor.min(s.line.text.len());
            });
        }
    }

    /// Does `action`; `selection` is the part of the line that is selected, if any. Returns the calculation `=` finished.
    pub fn dispatch(&mut self, action: Action, selection: Option<Range<usize>>) -> Option<Calculation> {
        let selection = selection.filter(|r| r.start < r.end && r.end <= self.line.text.len());
        match action {
            Action::Key(c) => self.change(|s| s.key(c, selection)),
            Action::Backspace => self.change(|s| s.backspace(selection)),
            Action::Clear => self.change(|s| s.line = Line::default()),
            Action::ToggleSign => self.change(State::toggle_sign),
            Action::Paste(text) => {
                let clean = clean_paste(&text);
                self.change(|s| {
                    if s.line.answered {
                        s.line = Line::default();
                    }
                    s.insert(&clean, selection)
                });
            }
            Action::InsertResult(text) => self.change(|s| s.insert_result(&text, selection)),
            Action::Load(text) => self.change(|s| {
                s.line = Line { text: text.chars().take(MAX_INPUT).collect(), ..Line::default() };
                s.line.cursor = s.line.text.len();
            }),
            Action::Equals => return self.equals(),
            Action::Undo => self.step(true),
            Action::Redo => self.step(false),
        }
        None
    }

    fn change(&mut self, edit: impl FnOnce(&mut Self)) {
        let before = self.line.clone();
        self.error = None;
        edit(self);
        if self.line != before {
            self.undo.push(before);
            if self.undo.len() > MAX_UNDO {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
    }

    fn step(&mut self, back: bool) {
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        if let Some(line) = from.pop() {
            to.push(std::mem::replace(&mut self.line, line));
            self.error = None;
        }
    }

    fn insert(&mut self, text: &str, selection: Option<Range<usize>>) {
        let range = selection.unwrap_or(self.line.cursor..self.line.cursor);
        let new: Vec<char> = text.chars().collect();
        if self.line.text.len() - range.len() + new.len() > MAX_INPUT {
            return;
        }
        self.line.cursor = range.start + new.len();
        self.line.text.splice(range, new);
        self.line.answered = false;
    }

    fn key(&mut self, typed: char, selection: Option<Range<usize>>) {
        let c = match typed {
            '*' => '×',
            '/' => '÷',
            '-' => '−',
            c => c,
        };
        let binary = is_operator(c);
        let extends = binary || matches!(c, '%' | '!');
        if self.line.answered && selection.is_none() && !extends {
            self.line = Line::default();
        }
        let at = selection.as_ref().map_or(self.line.cursor, |r| r.start);
        if c == self.style.decimal && selection.is_none() && self.in_number_with_decimal() {
            return;
        }
        if binary && selection.is_none() {
            let before = at.checked_sub(1).map(|i| self.line.text[i]);
            match before {
                // Only a minus can start a calculation.
                None | Some('(') | Some('√') if c != '−' => return,
                // 5 × −3 is fine; otherwise the new sign takes the place of the old one.
                Some(old) if is_operator(old) && !(c == '−' && matches!(old, '×' | '÷' | '^')) => {
                    let mut start = at - 1;
                    while start > 0 && is_operator(self.line.text[start - 1]) {
                        start -= 1;
                    }
                    if start == 0 && c != '−' {
                        return; // the minus at the front has nothing before it to join
                    }
                    return self.insert(&c.to_string(), Some(start..at));
                }
                _ => {}
            }
        }
        self.insert(&c.to_string(), selection);
    }

    fn backspace(&mut self, selection: Option<Range<usize>>) {
        if selection.is_some() {
            self.insert("", selection);
        } else if self.line.cursor > 0 {
            let at = self.line.cursor;
            self.insert("", Some(at - 1..at));
        }
        if self.line.text.is_empty() {
            self.line.above.clear();
        }
    }

    fn insert_result(&mut self, text: &str, selection: Option<Range<usize>>) {
        if self.line.answered && selection.is_none() {
            self.line = Line::default();
        }
        // A negative number in the middle of a calculation gets brackets.
        let at = selection.as_ref().map_or(self.line.cursor, |r| r.start);
        if text.starts_with('−') && at > 0 && self.line.text[at - 1] != '(' {
            self.insert(&format!("({text})"), selection);
        } else {
            self.insert(text, selection);
        }
    }

    /// The number the cursor is in or right behind.
    fn number_at_cursor(&self) -> Option<Range<usize>> {
        let text = &self.line.text;
        let mut i = 0;
        while i < text.len() {
            if text[i].is_ascii_digit() || text[i] == self.style.decimal {
                let end = number_end(text, i, self.style);
                if (i..=end).contains(&self.line.cursor) {
                    return Some(i..end);
                }
                i = end;
            } else {
                i += 1;
            }
        }
        None
    }

    fn in_number_with_decimal(&self) -> bool {
        self.number_at_cursor().is_some_and(|r| {
            self.line.cursor > r.start && self.line.text[r].iter().any(|c| *c == self.style.decimal || *c == 'e')
        })
    }

    /// `±`: turns the sign of the number at the cursor round, with brackets where the minus would be read as "take away".
    fn toggle_sign(&mut self) {
        let text = &self.line.text;
        // Behind the bracket of "(−5)", the number inside is meant.
        let behind_bracket = self.line.cursor > 0 && text[self.line.cursor - 1] == ')';
        if behind_bracket {
            self.line.cursor -= 1;
        }
        let number = self.number_at_cursor();
        let text = &self.line.text;
        match number {
            Some(n) if n.start >= 2 && text[n.start - 2..n.start] == ['(', '−'] && text.get(n.end) == Some(&')') => {
                self.line.text.remove(n.end);
                self.line.text.drain(n.start - 2..n.start);
                self.line.cursor -= 2;
            }
            _ if behind_bracket => self.line.cursor += 1,
            Some(n) if n.start == 1 && text[0] == '−' => {
                self.line.text.remove(0);
                self.line.cursor -= 1;
            }
            Some(n) if n.start == 0 => {
                self.line.text.insert(0, '−');
                self.line.cursor += 1;
            }
            Some(n) => {
                self.line.text.insert(n.end, ')');
                self.line.text.splice(n.start..n.start, ['(', '−']);
                self.line.cursor = n.end + 3;
            }
            None => {
                let at = self.line.cursor;
                match at.checked_sub(1).map(|i| self.line.text[i]) {
                    Some('−') if at == 1 || self.line.text[at - 2] == '(' => self.insert("", Some(at - 1..at)),
                    None | Some('(') => self.insert("−", None),
                    Some(c) if is_operator(c) => self.insert("(−", None),
                    _ => {}
                }
            }
        }
    }

    fn equals(&mut self) -> Option<Calculation> {
        let expression = self.text();
        if self.line.answered || self.line.text.is_empty() {
            return None;
        }
        match self.evaluate(&expression) {
            Err(e) => {
                self.error = Some(e);
                None
            }
            Ok(_) if !is_calculation(&expression, self.style) => None,
            Ok(value) => {
                let result = value.display(self.style);
                self.remember(&result, &value);
                self.change(|s| {
                    let text: Vec<char> = result.chars().collect();
                    s.line = Line { cursor: text.len(), text, answered: true, above: expression.clone() };
                });
                Some(Calculation { expression, result, value })
            }
        }
    }
}

fn is_operator(c: char) -> bool {
    matches!(c, '+' | '−' | '×' | '÷' | '^')
}

/// Pasted text on one line, in the calculator's own signs, without a "=" at the end.
fn clean_paste(text: &str) -> String {
    text.trim()
        .trim_end_matches('=')
        .chars()
        .filter(|c| !c.is_whitespace() && !c.is_control())
        .map(|c| match c {
            '*' | '·' => '×',
            '/' => '÷',
            '-' | '–' => '−',
            c => c,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Presses the keys of `keys` one by one: `=` is equals, `<` backspace, `~` the ± key, `C` clear.
    fn press(state: &mut State, keys: &str) {
        for c in keys.chars() {
            let action = match c {
                '=' => Action::Equals,
                '<' => Action::Backspace,
                '~' => Action::ToggleSign,
                'C' => Action::Clear,
                c => Action::Key(c),
            };
            state.dispatch(action, None);
        }
    }

    fn after(keys: &str) -> String {
        let mut state = State::default();
        press(&mut state, keys);
        state.text()
    }

    #[test]
    fn typing() {
        for (keys, expected) in [
            ("12+3", "12+3"),
            ("2*3/4-1", "2×3÷4−1"),
            ("12+3=", "15"),
            ("5+3=2", "2"),
            ("5+3=+2=", "10"),
            ("5+3=%", "8%"),
            ("5+*3", "5×3"),
            ("5*-3", "5×−3"),
            ("5*-+3", "5+3"),
            ("*5", "5"),
            ("-5", "−5"),
            ("-+5", "−5"),
            ("1.2.3", "1.23"),
            ("1.2+3.4", "1.2+3.4"),
            ("(+5", "(5"),
            ("12<", "1"),
            ("1C", ""),
            ("5=", "5"),
            ("5==", "5"),
            ("=", ""),
        ] {
            assert_eq!(after(keys), expected, "{keys}");
        }
    }

    #[test]
    fn plus_minus_key() {
        for (keys, expected) in [
            ("5~", "−5"),
            ("5~~", "5"),
            ("3+5~", "3+(−5)"),
            ("3+5~~", "3+5"),
            ("3+5~=", "−2"),
            ("~5", "−5"),
            ("~~", ""),
            ("3*~5", "3×(−5"),
            ("(2+3)~", "(2+3)"),
            ("2+3=~", "−5"),
        ] {
            assert_eq!(after(keys), expected, "{keys}");
        }
    }

    #[test]
    fn results_are_used_again_in_full() {
        assert_eq!(after("1/3=*3="), "1");
        assert_eq!(after("0-1/3=*3="), "−1");
        assert_eq!(after("√2=^2="), "2");
        // Deleting a digit makes it an ordinary number again.
        assert_eq!(after("1/3=<*3="), "0.99999999999999");
    }

    #[test]
    fn a_result_from_the_history() {
        let mut state = State::default();
        state.remember("0.333333333333333", &Value::from_storage("1/3").unwrap());
        press(&mut state, "3*");
        state.dispatch(Action::InsertResult("0.333333333333333".into()), None);
        press(&mut state, "=");
        assert_eq!(state.text(), "1");
        press(&mut state, "C5-");
        state.dispatch(Action::InsertResult("−2".into()), None);
        assert_eq!(state.text(), "5−(−2)");
    }

    #[test]
    fn preview_while_typing() {
        for (keys, expected) in [
            ("5", None),
            ("5+", None),
            ("5+3", Some("8")),
            ("5+3*", Some("8")),
            ("5+3×(", Some("8")),
            ("5/0", None),
            ("5+3=", None),
            ("-5", None),
        ] {
            let mut state = State::default();
            press(&mut state, keys);
            assert_eq!(state.preview().as_deref(), expected, "{keys}");
        }
    }

    #[test]
    fn errors_stay_until_the_next_key() {
        let mut state = State::default();
        press(&mut state, "5/0=");
        assert_eq!(state.error(), Some(CalcError::DivideByZero));
        assert_eq!(state.text(), "5÷0");
        press(&mut state, "<");
        assert_eq!(state.error(), None);
    }

    #[test]
    fn keys_go_in_at_the_cursor_and_over_a_selection() {
        let mut state = State::default();
        press(&mut state, "125");
        state.move_cursor(2);
        press(&mut state, "+");
        assert_eq!((state.text().as_str(), state.cursor()), ("12+5", 3));
        state.dispatch(Action::Key('7'), Some(0..2));
        assert_eq!(state.text(), "7+5");
        state.dispatch(Action::Backspace, Some(1..3));
        assert_eq!(state.text(), "7");
    }

    #[test]
    fn undo_and_redo() {
        let mut state = State::default();
        press(&mut state, "2+3=");
        state.dispatch(Action::Undo, None);
        assert_eq!(state.text(), "2+3");
        state.dispatch(Action::Redo, None);
        assert_eq!((state.text().as_str(), state.above()), ("5", "2+3"));
        press(&mut state, "C");
        state.dispatch(Action::Undo, None);
        assert_eq!(state.text(), "5");
    }

    #[test]
    fn paste() {
        let mut state = State::default();
        state.dispatch(Action::Paste(" 1,200 * 2 - 5 =\n".into()), None);
        assert_eq!(state.text(), "1,200×2−5");
        press(&mut state, "=");
        assert_eq!(state.text(), "2,395");
        state.dispatch(Action::Paste("9".repeat(5000)), None);
        assert_eq!(state.text(), "", "a paste that is too long is left out");
    }

    #[test]
    fn a_finished_calculation_is_returned_once() {
        let mut state = State::default();
        press(&mut state, "6*7");
        let done = state.dispatch(Action::Equals, None).unwrap();
        assert_eq!((done.expression.as_str(), done.result.as_str()), ("6×7", "42"));
        assert_eq!(state.dispatch(Action::Equals, None), None);
    }
}
