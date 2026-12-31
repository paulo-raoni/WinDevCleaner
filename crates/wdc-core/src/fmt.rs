//! Human-readable formatting shared by the command line and the app. Everything here takes the
//! reader's language: Portuguese writes a decimal comma and `.` between thousands, English a
//! point and `,`. Machine output (JSON, MCP) does not go through this module.

use crate::i18n::Lang;

/// The thousands and the decimal separator of a language.
fn separators(lang: Lang) -> (char, char) {
    match lang {
        Lang::En => (',', '.'),
        Lang::PtBr => ('.', ','),
    }
}

/// Writes a plain number ("12345.67") with the separators of `lang`.
fn localized(lang: Lang, plain: &str) -> String {
    let (thousands, decimal) = separators(lang);
    let (digits, fraction) = plain.split_once('.').map_or((plain, None), |(d, f)| (d, Some(f)));
    let mut out = String::with_capacity(plain.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(thousands);
        }
        out.push(c);
    }
    if let Some(f) = fraction {
        out.push(decimal);
        out.push_str(f);
    }
    out
}

/// A value of a unit with the decimals it is shown with: none from 100, one from 10, two below.
/// The step is chosen by the rounded value, so 99.96 reads "100" and 9.996 reads "10.0".
fn rounded(value: f64) -> String {
    for (decimals, below) in [(2, 10.0), (1, 100.0)] {
        let text = format!("{value:.decimals$}");
        if text.parse::<f64>().is_ok_and(|v| v < below) {
            return text;
        }
    }
    format!("{value:.0}")
}

/// Formats a byte count in steps of 1024, with the units Windows Explorer writes (KB, MB, GB).
/// A value that rounds up to 1024 of a unit is written in the next one ("1.00 GB").
pub fn bytes(lang: Lang, n: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if n < 1024 {
        return format!("{n} B");
    }
    let mut value = n as f64 / 1024.0;
    let mut unit = 1;
    loop {
        let text = rounded(value);
        if unit == UNITS.len() - 1 || text.parse::<f64>().is_ok_and(|v| v < 1024.0) {
            return format!("{} {}", localized(lang, &text), UNITS[unit]);
        }
        value /= 1024.0;
        unit += 1;
    }
}

/// A change of size, with its sign: "+1.50 GB", "-20.0 MB".
pub fn signed(lang: Lang, delta: i64) -> String {
    let sign = if delta < 0 { "-" } else { "+" };
    format!("{sign}{}", bytes(lang, delta.unsigned_abs()))
}

/// Formats an integer with thousands separators ("1,000,000", "1.000.000").
pub fn count(lang: Lang, n: u64) -> String {
    localized(lang, &n.to_string())
}

/// A duration in seconds with one decimal, without the unit: "12.3", "12,3".
pub fn seconds(lang: Lang, ms: u64) -> String {
    localized(lang, &format!("{:.1}", ms as f64 / 1000.0))
}

/// A character that could break, reorder or hide the words around it: a line break or another
/// control, or an invisible format or direction character.
pub fn disturbs(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
}

#[cfg(test)]
mod tests {
    use super::*;

    const KB: u64 = 1024;
    const MB: u64 = 1024 * KB;
    const GB: u64 = 1024 * MB;
    const TB: u64 = 1024 * GB;

    /// The text in English and in Portuguese.
    fn both(n: u64) -> (String, String) {
        (bytes(Lang::En, n), bytes(Lang::PtBr, n))
    }

    fn pair(en: &str, pt: &str) -> (String, String) {
        (en.to_string(), pt.to_string())
    }

    #[test]
    fn formats_bytes_in_each_unit() {
        assert_eq!(both(0), pair("0 B", "0 B"));
        assert_eq!(both(1023), pair("1023 B", "1023 B"));
        assert_eq!(both(KB), pair("1.00 KB", "1,00 KB"));
        assert_eq!(both(64 * MB), pair("64.0 MB", "64,0 MB"));
        assert_eq!(both(8_600_000_000), pair("8.01 GB", "8,01 GB"));
        assert_eq!(both(3 * TB / 2), pair("1.50 TB", "1,50 TB"));
        assert_eq!(both(150 * GB), pair("150 GB", "150 GB"));
    }

    #[test]
    fn a_value_that_rounds_up_takes_the_next_step() {
        // 9.996 KB, 99.96 KB, 1023.7 KB, 1023.7 MB, 1023.7 GB.
        assert_eq!(both(10_236), pair("10.0 KB", "10,0 KB"));
        assert_eq!(both(102_359), pair("100 KB", "100 KB"));
        assert_eq!(both(1_048_269), pair("1.00 MB", "1,00 MB"));
        assert_eq!(both(10_237 * MB / 10), pair("1.00 GB", "1,00 GB"));
        assert_eq!(both(10_237 * GB / 10), pair("1.00 TB", "1,00 TB"));
    }

    #[test]
    fn the_last_unit_takes_the_thousands_separator() {
        assert_eq!(both(1000 * TB), pair("1,000 TB", "1.000 TB"));
        assert_eq!(both(u64::MAX), pair("16,777,216 TB", "16.777.216 TB"));
    }

    #[test]
    fn formats_signed_sizes() {
        assert_eq!(signed(Lang::En, 0), "+0 B");
        assert_eq!(signed(Lang::En, 3 * GB as i64 / 2), "+1.50 GB");
        assert_eq!(signed(Lang::PtBr, 3 * GB as i64 / 2), "+1,50 GB");
        assert_eq!(signed(Lang::En, -20 * MB as i64), "-20.0 MB");
        assert_eq!(signed(Lang::PtBr, -20 * MB as i64), "-20,0 MB");
        assert_eq!(signed(Lang::En, i64::MIN), "-8,388,608 TB");
        assert_eq!(signed(Lang::PtBr, i64::MIN), "-8.388.608 TB");
    }

    #[test]
    fn formats_counts() {
        for (n, en, pt) in [(0, "0", "0"), (999, "999", "999"), (1000, "1,000", "1.000"), (1_000_000, "1,000,000", "1.000.000")] {
            assert_eq!((count(Lang::En, n), count(Lang::PtBr, n)), pair(en, pt));
        }
    }

    #[test]
    fn a_count_and_a_size_in_portuguese_as_a_screen_writes_them() {
        assert_eq!((count(Lang::PtBr, 1234), bytes(Lang::PtBr, 4_070_000_000)), pair("1.234", "3,79 GB"));
    }

    #[test]
    fn formats_seconds() {
        assert_eq!((seconds(Lang::En, 12_345), seconds(Lang::PtBr, 12_345)), pair("12.3", "12,3"));
        assert_eq!((seconds(Lang::En, 1_234_500), seconds(Lang::PtBr, 1_234_500)), pair("1,234.5", "1.234,5"));
    }
}
