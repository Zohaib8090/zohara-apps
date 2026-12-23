//! From typed text to an answer.
//!
//! From loosest to tightest: `+ −`, then `× ÷` (and a missing sign, as in `2π` or `3(4+1)`), a leading minus, `^`, and
//! last `!` and `%`. So −2^2 is −4, as in school.
//!
//! `%` does what a pocket calculator does: after `+` or `−` it is a part of what stands before it (200 + 10% is 220),
//! everywhere else it is a hundredth (50% × 80 is 40).

use crate::value::{NumberStyle, Value};
use crate::CalcError;

/// Longer input is refused, which also keeps the recursion below shallow.
const MAX_CHARS: usize = 1000;
const MAX_DEPTH: usize = 100;

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(Value),
    Op(char),
    Open,
    Close,
    Root,
    Percent,
    Factorial,
}

/// Works out `text`. `known` gives the full value behind a rounded number the calculator wrote itself, looked up by the
/// number's plain digits; that is how 1 ÷ 3 = 0.333333333333333 and then × 3 still makes 1.
pub fn evaluate(text: &str, style: NumberStyle, known: &dyn Fn(&str) -> Option<Value>) -> Result<Value, CalcError> {
    let tokens = tokenize(text, style, known)?;
    if tokens.is_empty() {
        return Err(CalcError::Incomplete);
    }
    let mut parser = Parser { tokens, at: 0, depth: 0 };
    let value = parser.sum()?;
    if parser.at < parser.tokens.len() {
        return Err(CalcError::Syntax);
    }
    Ok(value)
}

/// The calculation is more than a number on its own, so an answer below it says something new.
pub fn is_calculation(text: &str, style: NumberStyle) -> bool {
    tokenize(text, style, &|_| None).is_ok_and(|t| {
        t.iter().any(|t| matches!(t, Token::Op(_) | Token::Root | Token::Percent | Token::Factorial))
            && !matches!(t.as_slice(), [Token::Op('-'), Token::Number(_)])
    })
}

/// The plain digits of a number as it was typed or shown: no grouping, `.` for the decimal sign.
pub(crate) fn plain_number(text: &str, style: NumberStyle) -> String {
    text.chars()
        .filter(|c| *c != style.group)
        .map(|c| if c == style.decimal { '.' } else if c == '−' { '-' } else { c })
        .collect()
}

fn tokenize(
    text: &str,
    style: NumberStyle,
    known: &dyn Fn(&str) -> Option<Value>,
) -> Result<Vec<Token>, CalcError> {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() > MAX_CHARS {
        return Err(CalcError::TooLarge);
    }
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() || c == style.decimal {
            let end = number_end(&chars, i, style);
            let plain = plain_number(&chars[i..end].iter().collect::<String>(), style);
            if plain == "." {
                return Err(if end == chars.len() { CalcError::Incomplete } else { CalcError::Syntax });
            }
            if !grouping_is_right(&chars[i..end], style) {
                return Err(CalcError::Syntax);
            }
            let value = match known(&plain) {
                Some(value) => value,
                None => Value::parse_decimal(&plain)?,
            };
            tokens.push(Token::Number(value));
            i = end;
            continue;
        }
        tokens.push(match c {
            '+' => Token::Op('+'),
            '-' | '−' | '–' => Token::Op('-'),
            '*' | '×' | '·' => Token::Op('*'),
            '/' | '÷' => Token::Op('/'),
            '^' => Token::Op('^'),
            '(' => Token::Open,
            ')' => Token::Close,
            '√' => Token::Root,
            '%' => Token::Percent,
            '!' => Token::Factorial,
            'π' => Token::Number(Value::Approx(std::f64::consts::PI)),
            c if c.is_whitespace() => {
                i += 1;
                continue;
            }
            _ => return Err(CalcError::Syntax),
        });
        i += 1;
    }
    Ok(tokens)
}

/// Grouping has to look like grouping, or "1,5" typed out of habit would quietly be read as 15. Groups of three, and the
/// groups of two of 1,00,000, are both in use; the last group is always three.
fn grouping_is_right(number: &[char], style: NumberStyle) -> bool {
    let whole = number.split(|c| *c == style.decimal || matches!(c, 'e' | 'E')).next().unwrap_or(number);
    let groups: Vec<usize> = whole.split(|c| *c == style.group).map(<[char]>::len).collect();
    match groups.as_slice() {
        [] | [_] => true,
        [first, middle @ .., last] => (1..=3).contains(first) && middle.iter().all(|n| matches!(n, 2 | 3)) && *last == 3,
    }
}

/// Where the number that starts at `start` ends: digits, one decimal sign, grouping between digits, and an exponent.
pub(crate) fn number_end(chars: &[char], start: usize, style: NumberStyle) -> usize {
    let digit = |i: usize| chars.get(i).is_some_and(char::is_ascii_digit);
    let mut i = start;
    let mut seen_decimal = false;
    while i < chars.len() {
        if digit(i) || (chars[i] == style.group && !seen_decimal && i > start && digit(i + 1)) {
            i += 1;
        } else if chars[i] == style.decimal && !seen_decimal {
            seen_decimal = true;
            i += 1;
        } else {
            break;
        }
    }
    if i > start && matches!(chars.get(i), Some('e' | 'E')) {
        let sign = usize::from(matches!(chars.get(i + 1), Some('-' | '−' | '+')));
        if digit(i + 1 + sign) {
            i += 1 + sign;
            while digit(i) {
                i += 1;
            }
        }
    }
    i
}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
    depth: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn take_op(&mut self, ops: &[char]) -> Option<char> {
        match self.peek() {
            Some(Token::Op(c)) if ops.contains(c) => {
                let c = *c;
                self.at += 1;
                Some(c)
            }
            _ => None,
        }
    }

    fn sum(&mut self) -> Result<Value, CalcError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(CalcError::TooLarge);
        }
        let mut left = self.product()?.value;
        while let Some(op) = self.take_op(&['+', '-']) {
            let right = self.product()?;
            let amount = if right.percent { left.clone().mul(right.value)? } else { right.value };
            left = if op == '+' { left.add(amount)? } else { left.sub(amount)? };
        }
        self.depth -= 1;
        Ok(left)
    }

    fn product(&mut self) -> Result<Term, CalcError> {
        let mut left = self.signed()?;
        loop {
            let op = match self.peek() {
                Some(Token::Op('*' | '/')) => self.take_op(&['*', '/']),
                // Two things side by side are multiplied: 2(3), 2π, 3√4.
                Some(Token::Number(_) | Token::Open | Token::Root) => Some('*'),
                _ => return Ok(left),
            };
            let right = self.signed()?.value;
            left = Term::plain(if op == Some('*') { left.value.mul(right)? } else { left.value.div(right)? });
        }
    }

    fn signed(&mut self) -> Result<Term, CalcError> {
        let mut negative = false;
        while let Some(op) = self.take_op(&['+', '-']) {
            negative ^= op == '-';
        }
        let term = self.power()?;
        Ok(if negative { Term { value: term.value.neg(), ..term } } else { term })
    }

    fn power(&mut self) -> Result<Term, CalcError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(CalcError::TooLarge);
        }
        let base = self.postfix()?;
        let term = if self.take_op(&['^']).is_some() {
            // Right to left: 2^3^2 is 2^9.
            let exponent = self.signed()?.value;
            Term::plain(base.value.pow(exponent)?)
        } else {
            base
        };
        self.depth -= 1;
        Ok(term)
    }

    fn postfix(&mut self) -> Result<Term, CalcError> {
        let mut term = Term::plain(self.atom()?);
        loop {
            match self.peek() {
                Some(Token::Percent) => {
                    term = Term { value: term.value.div(Value::from_int(100))?, percent: true };
                }
                Some(Token::Factorial) => term = Term::plain(term.value.factorial()?),
                _ => return Ok(term),
            }
            self.at += 1;
        }
    }

    fn atom(&mut self) -> Result<Value, CalcError> {
        let token = self.peek().cloned();
        self.at += 1;
        match token {
            Some(Token::Number(value)) => Ok(value),
            Some(Token::Open) => {
                let value = self.sum()?;
                match self.peek() {
                    Some(Token::Close) => self.at += 1,
                    None => {} // brackets left open at the end close by themselves
                    Some(_) => return Err(CalcError::Syntax),
                }
                Ok(value)
            }
            Some(Token::Root) => {
                self.depth += 1;
                if self.depth > MAX_DEPTH {
                    return Err(CalcError::TooLarge);
                }
                let value = self.atom()?.sqrt();
                self.depth -= 1;
                value
            }
            None => Err(CalcError::Incomplete),
            Some(_) => Err(CalcError::Syntax),
        }
    }
}

struct Term {
    value: Value,
    /// Written with a `%` and nothing after it, so `+` and `−` take it as a part of their left side.
    percent: bool,
}

impl Term {
    fn plain(value: Value) -> Self {
        Self { value, percent: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str) -> String {
        let style = NumberStyle::default();
        match evaluate(text, style, &|_| None) {
            Ok(v) => v.display(style),
            Err(e) => format!("{e:?}"),
        }
    }

    #[test]
    fn answers() {
        for (input, expected) in [
            ("0.1+0.2", "0.3"),
            ("1/3*3", "1"),
            ("1÷3", "0.333333333333333"),
            ("2÷3", "0.666666666666667"),
            ("2+3×4", "14"),
            ("(2+3)×4", "20"),
            ("10−2−3", "5"),
            ("100÷10÷5", "2"),
            ("2^3^2", "512"),
            ("−2^2", "−4"),
            ("(−2)^2", "4"),
            ("2^−1", "0.5"),
            ("2×−3", "−6"),
            ("2(3+4)", "14"),
            ("(2+3", "5"),
            ("√9", "3"),
            ("√(9+16)", "5"),
            ("√2^2", "2"),
            ("√0.25", "0.5"),
            ("3√4", "6"),
            ("π", "3.14159265358979"),
            ("5!", "120"),
            ("0!", "1"),
            (".5+5.", "5.5"),
            ("1,234,567.5×2", "2,469,135"),
            ("1,00,000+1", "100,001"),
            ("9999999999999999+1", "1e16"),
            ("9007199254740993", "9,007,199,254,740,993"),
            ("2^100", "1.26765060022823e30"),
            ("1÷10^9", "1e−9"),
            ("1.5e3", "1,500"),
            ("0.0000001", "0.0000001"),
            ("0^0", "1"),
            ("0^5", "0"),
            ("(−1)^3", "−1"),
            ("0.999999999999999999", "1"),
            ("999999999999999.96", "1,000,000,000,000,000"),
            ("0×5", "0"),
        ] {
            assert_eq!(run(input), expected, "{input}");
        }
    }

    #[test]
    fn percent_works_like_a_pocket_calculator() {
        for (input, expected) in [
            ("200+10%", "220"),
            ("200−10%", "180"),
            ("50%", "0.5"),
            ("50%×80", "40"),
            ("80×50%", "40"),
            ("200÷50%", "400"),
            ("100+50+10%", "165"),
            ("5+(200+10%)", "225"),
            ("200+10%×2", "200.2"),
            ("100+10%+10%", "121"),
        ] {
            assert_eq!(run(input), expected, "{input}");
        }
    }

    #[test]
    fn mistakes_are_named() {
        for (input, expected) in [
            ("", "Incomplete"),
            ("5+", "Incomplete"),
            ("(", "Incomplete"),
            (".", "Incomplete"),
            ("5÷0", "DivideByZero"),
            ("0^−1", "DivideByZero"),
            ("√(−1)", "NoRealAnswer"),
            ("(−8)^0.3", "NoRealAnswer"),
            ("2.5!", "Factorial"),
            ("(−3)!", "Factorial"),
            ("9^9^9", "TooLarge"),
            ("99999!", "TooLarge"),
            ("1e999999999", "TooLarge"),
            ("π^99999", "TooLarge"),
            ("5)", "Syntax"),
            ("()", "Syntax"),
            ("hello", "Syntax"),
            ("1,5", "Syntax"),
            ("1234,567", "Syntax"),
            ("12,34", "Syntax"),
            ("×5", "Syntax"),
        ] {
            assert_eq!(run(input), expected, "{input}");
        }
    }

    #[test]
    fn hostile_input_is_refused_quickly() {
        assert_eq!(run(&"(".repeat(900)), "TooLarge");
        assert_eq!(run(&"√".repeat(900)), "TooLarge");
        assert_eq!(run(&"2^".repeat(400)), "TooLarge");
        assert_eq!(run(&"9".repeat(2000)), "TooLarge");
        assert_eq!(run(&format!("1{}", "+9^9999!".repeat(20))), "TooLarge");
    }

    #[test]
    fn comma_decimals() {
        let style = NumberStyle { decimal: ',', group: '.' };
        let v = evaluate("1.234,5+0,5", style, &|_| None).unwrap();
        assert_eq!(v.display(style), "1.235");
        assert_eq!(evaluate("7÷2", style, &|_| None).unwrap().display(style), "3,5");
    }

    #[test]
    fn what_counts_as_a_calculation() {
        let style = NumberStyle::default();
        for text in ["5+3", "√9", "10%", "3!"] {
            assert!(is_calculation(text, style), "{text}");
        }
        for text in ["", "5", "−5", "1,234.5", "abc"] {
            assert!(!is_calculation(text, style), "{text}");
        }
    }

    #[test]
    fn storage_keeps_the_full_value() {
        let style = NumberStyle::default();
        for text in ["1÷3", "√2", "2^100", "0", "−7÷9"] {
            let v = evaluate(text, style, &|_| None).unwrap();
            assert_eq!(Value::from_storage(&v.to_storage()), Some(v), "{text}");
        }
        for bad in ["", "1/0", "x", "~inf", "~NaN"] {
            assert_eq!(Value::from_storage(bad), None, "{bad}");
        }
    }
}
