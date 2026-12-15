//! 許可の一覧(`.claude/outside_guard_permit.json`)の読み方。Python 版の `permitted` と、`datetime.fromisoformat`(Python 3.10 の読み方)。
//! 目次: from_iso / under / permitted
use crate::ctx::{Ctx, Dt};
use crate::pyjson::{loads, Json};
use crate::pypath::{dirname, realpath, PyErr};
use crate::pystr::{strip, tail1};

fn dim(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 {
                29
            } else {
                28
            }
        }
    }
}

/// 数字ちょうど n 桁(ASCII)
fn digits(b: &[u8], at: usize, n: usize) -> Option<u32> {
    if b.len() < at + n {
        return None;
    }
    let mut v = 0u32;
    for k in 0..n {
        let c = b[at + k];
        if !c.is_ascii_digit() {
            return None;
        }
        v = v * 10 + (c - b'0') as u32;
    }
    Some(v)
}

/// 時刻の部分 [HH[:MM[:SS[.fff[fff]]]]](時差なし)。CPython 3.10 の parse_hh_mm_ss_ff と同じ読み方
fn parse_time(t: &[u8]) -> Option<(u32, u32, u32, u32)> {
    let mut vals = [0u32; 3];
    let mut p = 0usize;
    let mut i = 0;
    while i < 3 {
        vals[i] = digits(t, p, 2)?;
        p += 2;
        let c = t.get(p).copied().unwrap_or(0);
        p += 1;
        if p >= t.len() {
            // 数字のすぐ後ろで終わりなら完了。1文字だけ余る(「12:」など)のは誤り
            return if c != 0 { None } else { Some((vals[0], vals[1], vals[2], 0)) };
        }
        if c == b':' {
            i += 1;
            continue;
        }
        if c == b'.' {
            break;
        }
        return None;
    }
    // ここへ来るのは「.」で抜けたときと、秒の後ろに「:」が来たとき(CPython 3.10 はどちらも小数部として読む)
    let rem = t.len() - p;
    if !(rem == 6 || rem == 3) {
        return None;
    }
    let mut us = digits(t, p, rem)?;
    if rem == 3 {
        us *= 1000;
    }
    Some((vals[0], vals[1], vals[2], us))
}

/// datetime.fromisoformat(s)(Python 3.10)。時差つき(+09:00・Z など)や読めない形は None
/// (時差つきは、時差なしの「いま」と比べて TypeError になり、許可の一覧では読めない項目として飛ばされるので、None と同じ扱い)。
pub fn from_iso(s: &str) -> Option<Dt> {
    let b = s.as_bytes();
    if b.len() < 10 {
        return None;
    }
    let year = digits(b, 0, 4)?;
    if b[4] != b'-' {
        return None;
    }
    let month = digits(b, 5, 2)?;
    if b[7] != b'-' {
        return None;
    }
    let day = digits(b, 8, 2)?;
    if year < 1 || !(1..=12).contains(&month) || day < 1 || day > dim(year as i32, month) {
        return None;
    }
    let (mut hh, mut mi, mut ss, mut us) = (0u32, 0u32, 0u32, 0u32);
    if b.len() > 10 {
        // 区切りは任意の1文字(UTF-8 で 1〜4 バイト)
        let step = if b[10] & 0x80 == 0 {
            11
        } else {
            match b[10] & 0xf0 {
                0xe0 => 13,
                0xf0 => 14,
                _ => 12,
            }
        };
        if b.len() < step {
            return None;
        }
        let t = &b[step..];
        if t.iter().any(|c| matches!(c, b'+' | b'-' | b'Z')) {
            return None; // 時差つき(または Z)は、どちらにしても許可の一覧では読めない項目
        }
        let (h, m, sc, u) = parse_time(t)?;
        if h > 23 || m > 59 || sc > 59 {
            return None;
        }
        hh = h;
        mi = m;
        ss = sc;
        us = u;
    }
    Some((year as i32, month, day, hh, mi, ss, us))
}

pub fn under(p: &str, root: &str) -> bool {
    p == root || p.starts_with(&format!("{}/", root.trim_end_matches('/')))
}

/// 普通のファイルだけ読む(名前付きパイプなどは開かない。開くと待ち続けて、止める判定を返せなくなる)
fn read_regular(p: &std::path::Path) -> Option<Vec<u8>> {
    use std::io::Read;
    if !std::fs::metadata(p).ok()?.is_file() {
        return None;
    }
    let mut oo = std::fs::OpenOptions::new();
    oo.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        oo.custom_flags(libc::O_NONBLOCK);
    }
    let mut f = oo.open(p).ok()?;
    if !f.metadata().ok()?.is_file() {
        return None;
    }
    let mut b = vec![];
    f.read_to_end(&mut b).ok()?;
    Some(b)
}

/// (通す?, 期限切れで落ちた物があるか)。許可の一覧の『道』の下で、期限内なら通す。
pub fn permitted(rp: &str, ctx: &Ctx) -> Result<(bool, bool), PyErr> {
    let bytes = match read_regular(&crate::pypath::pth(&ctx.permit)) {
        Some(b) => b,
        None => return Ok((false, false)),
    };
    let text = match String::from_utf8(bytes) {
        Ok(t) => t,
        Err(_) => return Ok((false, false)),
    };
    let d = match loads(&text, 985) {
        Ok(d) => d,
        Err(e) if e.kind == "RecursionError" => return Err(e),
        Err(_) => return Ok((false, false)),
    };
    let mut expired = false;
    let lst = match d.get("allow") {
        Some(Json::Arr(a)) => a.as_slice(),
        _ => &[], // 型が壊れた許可の一覧は空として扱う(落ちて通すのを防ぐ)
    };
    for e in lst {
        if !e.is_dict() {
            continue;
        }
        let appr = e.get("approval").filter(|v| v.truthy());
        let blank = match appr {
            None => true,
            Some(Json::Str(s)) => strip(s).is_empty(),
            Some(_) => false,
        };
        if blank {
            continue;
        }
        let road = e.get("path").filter(|v| v.truthy()).map(|v| v.py_str()).unwrap_or_default();
        // 展開するのは「~」と「~/」だけ。「~ユーザー名」は読めない行として飛ばす(Python 版はホームの後ろへ名前をつなげていた)
        let road = if road == "~" || road.starts_with("~/") {
            format!("{}{}", ctx.home, tail1(&road))
        } else if road.starts_with('~') {
            continue;
        } else {
            road
        };
        if !road.starts_with('/') {
            continue;
        }
        let road = match realpath(&road) {
            Ok(r) => r,
            Err(e) if e.kind == "ValueError" => continue,
            Err(e) => return Err(e),
        };
        if road == "/" || road == ctx.home || road == dirname(&ctx.home) || road.trim_matches('/').split('/').count() < 3 {
            continue; // 広すぎる道は無効
        }
        let lim: Option<Dt> = match e.get("expires").filter(|v| v.truthy()) {
            Some(Json::Str(s)) => from_iso(s),
            Some(_) => None, // 文字列でない期限(TypeError)
            None => match e.get("date") {
                Some(Json::Str(d)) => from_iso(&format!("{}T23:59:59.999999", d)),
                _ => None, // date が無い・文字列でない(読めない)
            },
        };
        let lim = match lim {
            Some(l) => l,
            None => continue,
        };
        let alive = lim >= ctx.now;
        if under(rp, &road) {
            if alive {
                return Ok((true, false));
            }
            expired = true;
        }
    }
    Ok((false, expired))
}
