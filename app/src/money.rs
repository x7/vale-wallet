fn is_grouped(whole: &str) -> bool {
    let mut groups = whole.split(',');
    let first = groups.next().unwrap_or_default();

    (1..=3).contains(&first.len()) && !first.starts_with('0') && groups.all(|g| g.len() == 3)
}

pub fn strip_commas(text: &str) -> Option<String> {
    let text = text.trim();
    let (whole, frac) = text.split_once('.').unwrap_or((text, ""));
    if frac.contains(',') || (whole.contains(',') && !is_grouped(whole)) {
        return None;
    }

    Some(text.replace(',', ""))
}

pub fn parse_units(text: &str, decimals: u8) -> Option<u128> {
    let text = strip_commas(text)?;
    if text.is_empty() || text == "." {
        return None;
    }

    let (whole, frac) = text.split_once('.').unwrap_or((&text, ""));
    let all_digits = whole.chars().chain(frac.chars()).all(|c| c.is_ascii_digit());
    if !all_digits || frac.len() > decimals as usize {
        return None;
    }

    let mut digits = String::from(whole);
    digits.push_str(frac);
    digits.push_str(&"0".repeat(decimals as usize - frac.len()));
    let trimmed = digits.trim_start_matches('0');
    if trimmed.is_empty() {
        return Some(0);
    }

    trimmed.parse::<u128>().ok()
}

pub fn units_string(amount: u128, decimals: u8) -> String {
    let raw = amount.to_string();
    let d = decimals as usize;
    let padded = format!("{raw:0>width$}", width = d + 1);
    let (whole, frac) = padded.split_at(padded.len() - d);
    let frac = frac.trim_end_matches('0');

    match frac.is_empty() {
        true => whole.to_string(),
        false => format!("{whole}.{frac}"),
    }
}

pub fn to_f64(amount: u128, decimals: u8) -> f64 {
    amount as f64 / 10f64.powi(decimals as i32)
}

pub fn group(whole: &str) -> String {
    let mut out = String::new();
    let len = whole.len();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            out.push(',');
        }

        out.push(c);
    }

    out
}

fn trim_frac(whole: &str, frac: &str, keep: usize) -> String {
    let frac: String = frac.chars().take(keep).collect();
    let frac = frac.trim_end_matches('0');

    match frac.is_empty() {
        true => group(whole),
        false => format!("{}.{frac}", group(whole)),
    }
}

pub fn amount(amount: u128, decimals: u8) -> String {
    let exact = units_string(amount, decimals);
    let (whole, frac) = exact.split_once('.').unwrap_or((&exact, ""));
    if whole.len() >= 4 {
        return trim_frac(whole, frac, 2);
    }

    if whole != "0" {
        return trim_frac(whole, frac, 4);
    }

    let zeros = frac.chars().take_while(|c| *c == '0').count();
    if zeros >= 8 && amount > 0 {
        return "<0.00000001".to_string();
    }

    trim_frac(whole, frac, (zeros + 4).min(decimals as usize))
}

pub fn amount_with(value: u128, decimals: u8, symbol: &str) -> String {
    format!("{} {symbol}", amount(value, decimals))
}

pub fn fiat(value: f64) -> String {
    let negative = value < 0.0;
    let abs = value.abs();
    let cents = (abs * 100.0).round() as u128;
    let whole = (cents / 100).to_string();
    let body = format!("${}.{:02}", group(&whole), cents % 100);

    match negative {
        true => format!("-{body}"),
        false => body,
    }
}

pub fn small_fiat(value: f64) -> String {
    if value > 0.0 && value < 0.01 {
        return "<$0.01".to_string();
    }

    fiat(value)
}

pub fn signed_fiat(value: f64) -> String {
    match value < 0.0 {
        true => fiat(value),
        false => format!("+{}", fiat(value)),
    }
}

pub fn price(value: f64) -> String {
    if value >= 1.0 || value == 0.0 {
        return fiat(value);
    }

    let digits = (-value.log10()).ceil() as usize + 3;
    let text = format!("{value:.digits$}");
    if text.starts_with('1') {
        return fiat(value);
    }

    let trimmed = text.trim_end_matches('0');

    format!("${trimmed}")
}

pub fn percent(change: f64) -> String {
    let sign = match change < 0.0 {
        true => "-",
        false => "+",
    };

    format!("{sign}{:.2}%", change.abs())
}

pub fn short_address(address: &str) -> String {
    let chars: Vec<char> = address.chars().collect();
    if chars.len() <= 14 {
        return address.to_string();
    }

    let head: String = chars[..6].iter().collect();
    let tail: String = chars[chars.len() - 6..].iter().collect();

    format!("{head}…{tail}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_units() {
        assert_eq!(parse_units("1.5", 8), Some(150_000_000));
        assert_eq!(parse_units("0.00000001", 8), Some(1));
        assert_eq!(parse_units("0.000000001", 8), None);
        assert_eq!(parse_units("1,000", 2), Some(100_000));
        assert_eq!(parse_units("abc", 2), None);
        assert_eq!(parse_units("0", 18), Some(0));
    }

    #[test]
    fn rejects_decimal_commas() {
        for text in ["0,5", "0,05", "0,005", "1,5", "12,34", ",5", "1,,000", "1000,000", "1.234,56", "1.5,0"] {
            assert_eq!(parse_units(text, 8), None, "{text}");
        }

        assert_eq!(parse_units("1,234.56", 2), Some(123_456));
        assert_eq!(parse_units("12,345,678", 0), Some(12_345_678));
        assert_eq!(strip_commas(" 1,234.5 "), Some("1234.5".to_string()));
    }

    #[test]
    fn formats() {
        assert_eq!(units_string(150_000_000, 8), "1.5");
        assert_eq!(units_string(1, 8), "0.00000001");
        assert_eq!(amount(123_456_789_000, 8), "1,234.56");
        assert_eq!(amount(123_456_789, 8), "1.2345");
        assert_eq!(amount(1_234, 8), "0.00001234");
        assert_eq!(amount(1, 18), "<0.00000001");
        assert_eq!(fiat(1234567.891), "$1,234,567.89");
        assert_eq!(fiat(-3.2), "-$3.20");
        assert_eq!(price(0.00001234), "$0.00001234");
        assert_eq!(price(0.99996), "$1.00");
        assert_eq!(percent(-1.234), "-1.23%");
        assert_eq!(short_address("bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu"), "bc1qcr…306fyu");
    }
}
