//! How the user's language writes numbers.

use zohara_calc_engine::NumberStyle;

/// The signs of the current locale. Call after GTK has started, which is what loads the locale.
pub fn number_style() -> NumberStyle {
    from_signs(langinfo(libc::RADIXCHAR), langinfo(libc::THOUSEP))
}

fn langinfo(item: libc::nl_item) -> String {
    // SAFETY: nl_langinfo returns a valid C string for these items; it is copied before anything can change it.
    unsafe {
        let text = libc::nl_langinfo(item);
        if text.is_null() {
            return String::new();
        }
        std::ffi::CStr::from_ptr(text).to_string_lossy().into_owned()
    }
}

fn from_signs(decimal: String, group: String) -> NumberStyle {
    let single = |s: &str| s.chars().next().filter(|_| s.chars().count() == 1);
    let decimal = if single(&decimal) == Some(',') { ',' } else { '.' };
    let other = if decimal == ',' { '.' } else { ',' };
    // Some locales group with a letter-like or missing sign; keep to signs that can't be mistaken for anything else.
    let group = single(&group).filter(|c| matches!(c, ',' | '.' | '\'' | '’' | '\u{a0}' | '\u{202f}') && *c != decimal);
    NumberStyle { decimal, group: group.unwrap_or(other) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs() {
        for (decimal, group, expected) in [
            (".", ",", ('.', ',')),
            (",", ".", (',', '.')),
            (",", "\u{202f}", (',', '\u{202f}')),
            (".", "", ('.', ',')),
            (",", "", (',', '.')),
            ("٫", "٬", ('.', ',')),
        ] {
            let s = from_signs(decimal.into(), group.into());
            assert_eq!((s.decimal, s.group), expected);
        }
    }
}
