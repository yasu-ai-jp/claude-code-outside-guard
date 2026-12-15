//! Python の文字・文字列の振る舞いを Rust で写した小物(判定を Python 版と同じにするため)。
//! 目次: 文字の種類(\w \d isdigit isspace) / strip / 先頭から n 文字 / repr(文字列・実数)
use crate::pytables::{DECIMAL, DIGIT, NONPRINT, WORD};

fn in_table(t: &[(u32, u32)], c: char) -> bool {
    let c = c as u32;
    t.binary_search_by(|&(a, b)| {
        if c < a {
            std::cmp::Ordering::Greater
        } else if c > b {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Equal
        }
    })
    .is_ok()
}

/// 正規表現の `\w`(str.isalnum() か _)
pub fn is_word(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_alphanumeric() || c == '_';
    }
    in_table(WORD, c)
}
/// 正規表現の `\d`(Unicode の十進数字)
pub fn is_decimal(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_digit();
    }
    in_table(DECIMAL, c)
}
/// str.isdigit() の1文字分
pub fn is_digit_char(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_digit();
    }
    in_table(DIGIT, c)
}
/// str.isdigit()(空は偽)
pub fn isdigit(s: &str) -> bool {
    !s.is_empty() && s.chars().all(is_digit_char)
}
/// str.isspace() の文字(正規表現の `\s` も同じ)
pub fn is_space(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\u{0b}' | '\u{0c}' | '\r' | '\u{1c}'..='\u{1f}' | ' ' | '\u{85}' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}')
}
/// str.strip()(引数なし)
pub fn strip(s: &str) -> &str {
    s.trim_matches(is_space)
}
/// 先頭から n 文字(Python の s[:n])
pub fn head_chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}
/// s[1:](先頭の1文字を捨てる)
pub fn tail1(s: &str) -> &str {
    let mut it = s.chars();
    it.next();
    it.as_str()
}
/// `[A-Za-z_]\w*=` で始まるか(`^[A-Za-z_]\w*=` の match)。始まるなら (名前, = の後ろ) を返す
pub fn assign_prefix(s: &str) -> Option<(&str, &str)> {
    let mut it = s.char_indices();
    match it.next() {
        Some((_, c)) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return None,
    }
    for (i, c) in it {
        if c == '=' {
            return Some((&s[..i], &s[i + 1..]));
        }
        if !is_word(c) {
            return None;
        }
    }
    None
}

// ---------- repr ----------
/// Python の repr(str)
pub fn repr_str(s: &str) -> String {
    let q = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
    let mut out = String::new();
    out.push(q);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == q => {
                out.push('\\');
                out.push(c)
            }
            c if (c as u32) < 0x20 || c as u32 == 0x7f => out.push_str(&format!("\\x{:02x}", c as u32)),
            c if c.is_ascii() => out.push(c),
            c if in_table(NONPRINT, c) => {
                let n = c as u32;
                if n <= 0xff {
                    out.push_str(&format!("\\x{:02x}", n))
                } else if n <= 0xffff {
                    out.push_str(&format!("\\u{:04x}", n))
                } else {
                    out.push_str(&format!("\\U{:08x}", n))
                }
            }
            c => out.push(c),
        }
    }
    out.push(q);
    out
}

/// Python の repr(float)(最短の表記・指数は 16 桁以上か 1e-4 未満)
pub fn repr_float(f: f64) -> String {
    if f.is_nan() {
        return "nan".into();
    }
    if f.is_infinite() {
        return if f > 0.0 { "inf".into() } else { "-inf".into() };
    }
    if f == 0.0 {
        return if f.is_sign_negative() { "-0.0".into() } else { "0.0".into() };
    }
    let e = format!("{:e}", f.abs()); // 例 1.2345e-5
    let (mant, exp) = e.split_once('e').unwrap();
    let exp: i32 = exp.parse().unwrap();
    let digits: String = mant.chars().filter(|c| *c != '.').collect();
    let decpt = exp + 1; // 小数点の位置(digits の何桁目の後か)
    let sign = if f < 0.0 { "-" } else { "" };
    if decpt > 16 || decpt <= -4 {
        let mut s = String::from(sign);
        s.push_str(&digits[..1]);
        if digits.len() > 1 {
            s.push('.');
            s.push_str(&digits[1..]);
        }
        let x = decpt - 1;
        s.push_str(&format!("e{}{:02}", if x < 0 { '-' } else { '+' }, x.abs()));
        s
    } else if decpt <= 0 {
        format!("{}0.{}{}", sign, "0".repeat((-decpt) as usize), digits)
    } else if (decpt as usize) >= digits.len() {
        format!("{}{}{}.0", sign, digits, "0".repeat(decpt as usize - digits.len()))
    } else {
        format!("{}{}.{}", sign, &digits[..decpt as usize], &digits[decpt as usize..])
    }
}

/// s[:n](文字数で切る)
pub fn slice_to(s: &str, n: usize) -> &str {
    match s.char_indices().nth(n) {
        Some((i, _)) => &s[..i],
        None => s,
    }
}
/// s[n:](文字数で切る)
pub fn slice_from(s: &str, n: usize) -> &str {
    match s.char_indices().nth(n) {
        Some((i, _)) => &s[i..],
        None => "",
    }
}
/// 正規表現の `$`(行末か、最後の改行の手前)に合わせて、最後の改行を1つ落とす
pub fn dollar_end(s: &str) -> &str {
    s.strip_suffix('\n').unwrap_or(s)
}
/// `^[A-Za-z_]\w*=(.*)$` の match(`.` は改行に当たらない・`$` は最後の改行の手前でもよい)。(名前, 値)
pub fn assign_full(s: &str) -> Option<(&str, &str)> {
    let (name, rest) = assign_prefix(s)?;
    let v = dollar_end(rest);
    if v.contains('\n') {
        None
    } else {
        Some((name, v))
    }
}
