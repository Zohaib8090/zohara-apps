//! The maths and the editing rules of Zohara Calculator, without any GTK.
//!
//! * [`value`]: a number, kept as an exact fraction for as long as possible, and how it is written on screen.
//! * [`expr`]: turns what was typed into a tree and works it out.
//! * [`state`]: what each key does to the line being typed.

pub mod expr;
pub mod state;
pub mod value;

pub use expr::evaluate;
pub use state::{Action, Calculation, State};
pub use value::{NumberStyle, Value};

/// Why a calculation has no answer. The `Display` text is shown to the user as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalcError {
    /// Nothing wrong so far, but the calculation stops in the middle ("5 +").
    Incomplete,
    /// Something that is not part of a calculation.
    Syntax,
    DivideByZero,
    TooLarge,
    /// Real numbers have no answer for this, such as the square root of a negative number.
    NoRealAnswer,
    /// `!` works on whole numbers from 0 up.
    Factorial,
}

impl std::fmt::Display for CalcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            CalcError::Incomplete => "The calculation isn’t finished",
            CalcError::Syntax => "That isn’t a calculation",
            CalcError::DivideByZero => "Can’t divide by zero",
            CalcError::TooLarge => "The result is too large",
            CalcError::NoRealAnswer => "No real number is the answer",
            CalcError::Factorial => "Factorial needs a whole number, 0 or more",
        })
    }
}

impl std::error::Error for CalcError {}
