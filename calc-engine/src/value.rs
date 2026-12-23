//! One number. Fractions stay exact, so 1 ÷ 3 × 3 is 1 and 0.1 + 0.2 is 0.3; only results that have no exact form
//! (a square root, π) are kept as an ordinary floating-point number.

use crate::CalcError;
use num_bigint::{BigInt, Sign};
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Pow, Signed, ToPrimitive, Zero};

/// Results are shown with at most this many digits.
const DIGITS: usize = 15;
/// Whole numbers up to this many digits are written out in full; longer ones become 1.5e20.
const MAX_WHOLE_DIGITS: i64 = 16;
/// Exact numbers may not grow past this many bits (about 30 000 digits), so 9^9^9 is refused instead of freezing the app.
const MAX_BITS: u64 = 100_000;

/// How numbers are written: `1,234.5` or `1.234,5`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NumberStyle {
    pub decimal: char,
    pub group: char,
}

impl Default for NumberStyle {
    fn default() -> Self {
        Self { decimal: '.', group: ',' }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Exact(BigRational),
    Approx(f64),
}

// `add`, `div` and the rest can fail, so they are not the operators of the standard library.
#[allow(clippy::should_implement_trait)]
impl Value {
    pub fn from_int(n: i64) -> Self {
        Value::Exact(BigRational::from_integer(n.into()))
    }

    /// Reads plain digits with an optional `.` and exponent (`1.5e20`). No grouping.
    pub fn parse_decimal(text: &str) -> Result<Self, CalcError> {
        let (mantissa, exponent) = match text.split_once(['e', 'E']) {
            Some((m, e)) => (m, e.parse::<i32>().map_err(|_| CalcError::Syntax)?),
            None => (text, 0),
        };
        let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        let digits = format!("{whole}{fraction}");
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return Err(CalcError::Syntax);
        }
        let number: BigInt = digits.parse().map_err(|_| CalcError::Syntax)?;
        let shift = exponent as i64 - fraction.len() as i64;
        if shift.unsigned_abs() > MAX_BITS / 4 {
            return Err(CalcError::TooLarge);
        }
        let power = Pow::pow(BigInt::from(10), shift.unsigned_abs());
        exact(if shift >= 0 { BigRational::from_integer(number * power) } else { BigRational::new(number, power) })
    }

    pub fn to_f64(&self) -> f64 {
        match self {
            Value::Exact(r) => ratio_to_f64(r),
            Value::Approx(f) => *f,
        }
    }

    pub fn is_zero(&self) -> bool {
        match self {
            Value::Exact(r) => r.is_zero(),
            Value::Approx(f) => *f == 0.0,
        }
    }

    pub fn neg(self) -> Self {
        match self {
            Value::Exact(r) => Value::Exact(-r),
            Value::Approx(f) => Value::Approx(-f),
        }
    }

    pub fn add(self, other: Self) -> Result<Self, CalcError> {
        both(self, other, |a, b| a + b, |a, b| a + b)
    }

    pub fn sub(self, other: Self) -> Result<Self, CalcError> {
        both(self, other, |a, b| a - b, |a, b| a - b)
    }

    pub fn mul(self, other: Self) -> Result<Self, CalcError> {
        both(self, other, |a, b| a * b, |a, b| a * b)
    }

    pub fn div(self, other: Self) -> Result<Self, CalcError> {
        if other.is_zero() {
            return Err(CalcError::DivideByZero);
        }
        both(self, other, |a, b| a / b, |a, b| a / b)
    }

    pub fn pow(self, exponent: Self) -> Result<Self, CalcError> {
        if self.is_zero() && exponent.to_f64() < 0.0 {
            return Err(CalcError::DivideByZero);
        }
        if let (Value::Exact(base), Value::Exact(exp)) = (&self, &exponent) {
            if exp.is_integer() {
                let one = BigRational::one();
                if base.is_zero() || *base == one || *base == -one.clone() {
                    let even = exp.numer().is_even();
                    return Ok(Value::Exact(if exp.is_zero() || (even && !base.is_zero()) { one } else { base.clone() }));
                }
                let size = base.numer().bits().max(base.denom().bits());
                let n = exp.numer().abs().to_u64().filter(|n| n.saturating_mul(size) <= MAX_BITS);
                let n = n.ok_or(CalcError::TooLarge)?;
                let raised = BigRational::new(Pow::pow(base.numer().clone(), n), Pow::pow(base.denom().clone(), n));
                return exact(if exp.is_negative() { raised.recip() } else { raised });
            }
            // 9^0.5 is a root with an exact answer.
            if *exp == BigRational::new(1.into(), 2.into()) {
                return self.sqrt();
            }
        }
        approx(self.to_f64().powf(exponent.to_f64()))
    }

    pub fn sqrt(self) -> Result<Self, CalcError> {
        if self.to_f64() < 0.0 {
            return Err(CalcError::NoRealAnswer);
        }
        if let Value::Exact(r) = &self {
            let (n, d) = (r.numer().sqrt(), r.denom().sqrt());
            if &(&n * &n) == r.numer() && &(&d * &d) == r.denom() {
                return Ok(Value::Exact(BigRational::new(n, d)));
            }
        }
        approx(self.to_f64().sqrt())
    }

    pub fn factorial(self) -> Result<Self, CalcError> {
        // √4 squared and the like land on a whole number without being an exact one.
        let n = match &self {
            Value::Exact(r) if r.is_integer() && !r.is_negative() => r.to_integer(),
            Value::Approx(f) if f.fract() == 0.0 && *f >= 0.0 && *f < 1e15 => BigInt::from(*f as u64),
            _ => return Err(CalcError::Factorial),
        };
        let n = n.to_u64().filter(|n| *n <= 3000).ok_or(CalcError::TooLarge)?;
        Ok(Value::Exact(BigRational::from_integer((1..=n).map(BigInt::from).product())))
    }

    /// The number as shown on screen: grouped, at most 15 digits, `1.5e20` when it is very long or very small.
    pub fn display(&self, style: NumberStyle) -> String {
        let (negative, digits, exponent) = self.significant_digits();
        if digits.is_empty() {
            return "0".into();
        }
        let mut out = String::new();
        if negative {
            out.push('−');
        }
        // `exponent` is the power of ten of the first digit.
        if (-7..MAX_WHOLE_DIGITS).contains(&exponent) {
            let (whole, fraction) = if exponent >= 0 {
                let split = exponent as usize + 1;
                let padded = format!("{digits:0<split$}");
                (padded[..split].to_string(), padded[split..].to_string())
            } else {
                ("0".to_string(), format!("{}{digits}", "0".repeat((-exponent - 1) as usize)))
            };
            for (i, c) in whole.chars().enumerate() {
                if i > 0 && (whole.len() - i) % 3 == 0 {
                    out.push(style.group);
                }
                out.push(c);
            }
            if !fraction.is_empty() {
                out.push(style.decimal);
                out.push_str(&fraction);
            }
        } else {
            out.push_str(&digits[..1]);
            if digits.len() > 1 {
                out.push(style.decimal);
                out.push_str(&digits[1..]);
            }
            out.push('e');
            if exponent < 0 {
                out.push('−');
            }
            out.push_str(&exponent.unsigned_abs().to_string());
        }
        out
    }

    /// `1/3` for a fraction that a decimal can't show in full, for "Copy as fraction". Nothing for the rest.
    pub fn fraction(&self) -> Option<String> {
        match self {
            Value::Exact(r) if !r.is_integer() && r.numer().bits().max(r.denom().bits()) <= 128 => {
                Some(format!("{}/{}", r.numer(), r.denom()))
            }
            _ => None,
        }
    }

    /// The whole value as text, for the history file. [`Value::from_storage`] reads it back unchanged.
    pub fn to_storage(&self) -> String {
        match self {
            Value::Exact(r) => format!("{}/{}", r.numer(), r.denom()),
            Value::Approx(f) => format!("~{f:e}"),
        }
    }

    pub fn from_storage(text: &str) -> Option<Self> {
        if let Some(f) = text.strip_prefix('~') {
            return f.parse().ok().filter(|f: &f64| f.is_finite()).map(Value::Approx);
        }
        let (n, d) = text.split_once('/')?;
        let (n, d): (BigInt, BigInt) = (n.parse().ok()?, d.parse().ok()?);
        (!d.is_zero()).then(|| Value::Exact(BigRational::new(n, d)))
    }

    /// Sign, up to 15 digits without trailing zeros, and the power of ten of the first digit. No digits means zero.
    fn significant_digits(&self) -> (bool, String, i64) {
        let (negative, mut digits, exponent) = match self {
            Value::Approx(f) => {
                let text = format!("{:.*e}", DIGITS - 1, f.abs());
                let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
                (*f < 0.0, mantissa.replace('.', ""), exponent.parse().unwrap_or(0))
            }
            Value::Exact(r) => {
                let (n, d) = (r.numer().abs(), r.denom());
                // Whole numbers that are written out in full keep every digit.
                if r.is_integer() {
                    let text = n.to_string();
                    if text.len() as i64 <= MAX_WHOLE_DIGITS {
                        let exponent = text.len() as i64 - 1;
                        return (r.is_negative(), text.trim_end_matches('0').to_string(), exponent);
                    }
                }
                // Scale so the whole part has 15 or 16 digits, then round to 15.
                let estimate = n.to_string().len() as i64 - d.to_string().len() as i64;
                let shift = DIGITS as i64 - estimate;
                let ten = Pow::pow(BigInt::from(10), shift.unsigned_abs());
                let (n, d) = if shift >= 0 { (n * ten, d.clone()) } else { (n, d * ten) };
                let scaled = &n / &d;
                let extra = scaled.to_string().len().saturating_sub(DIGITS) as u32;
                let divisor = d * Pow::pow(BigInt::from(10), extra);
                let rounded: BigInt = (BigInt::from(2) * n + &divisor) / (BigInt::from(2) * divisor);
                let text = rounded.to_string();
                let exponent = text.len() as i64 - 1 + extra as i64 - shift;
                (r.is_negative(), text, exponent)
            }
        };
        digits.truncate(digits.trim_end_matches('0').len());
        (negative, digits, exponent)
    }
}

fn exact(r: BigRational) -> Result<Value, CalcError> {
    if r.numer().bits().max(r.denom().bits()) > MAX_BITS {
        return Err(CalcError::TooLarge);
    }
    Ok(Value::Exact(r))
}

fn approx(f: f64) -> Result<Value, CalcError> {
    if f.is_nan() {
        Err(CalcError::NoRealAnswer)
    } else if f.is_infinite() {
        Err(CalcError::TooLarge)
    } else {
        Ok(Value::Approx(f))
    }
}

fn both(
    a: Value,
    b: Value,
    on_exact: fn(BigRational, BigRational) -> BigRational,
    on_approx: fn(f64, f64) -> f64,
) -> Result<Value, CalcError> {
    match (a, b) {
        (Value::Exact(a), Value::Exact(b)) => exact(on_exact(a, b)),
        (a, b) => approx(on_approx(a.to_f64(), b.to_f64())),
    }
}

/// Also right when the top and the bottom are each too large for an `f64` but their quotient is not.
fn ratio_to_f64(r: &BigRational) -> f64 {
    let (n, d) = (r.numer(), r.denom());
    if let (Some(a), Some(b)) = (n.to_f64(), d.to_f64()) {
        if a.is_finite() && b.is_finite() {
            return a / b;
        }
    }
    let shift = n.bits() as i64 - d.bits() as i64 - 64;
    let magnitude: BigInt = if shift >= 0 { (n.abs() >> shift as u64) / d } else { (n.abs() << (-shift) as u64) / d };
    let f = magnitude.to_f64().unwrap_or(f64::INFINITY) * 2f64.powi(shift.clamp(-4000, 4000) as i32);
    if n.sign() == Sign::Minus { -f } else { f }
}
