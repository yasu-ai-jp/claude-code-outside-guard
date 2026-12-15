//! 単語の展開と、cp・mv・ln・install の先のフォルダの書き方をそろえる部分(Python 版の expand・operands・norm_t・tilde_t)。
//! 目次: Unknown・TErr / expand / operands / norm_t / tilde_t
use crate::ctx::Ctx;
use crate::pypath::PyErr;
use crate::pystr::{is_decimal, is_word, slice_from, slice_to};
use std::collections::HashMap;

/// 展開できない物(判定できない物として扱う)。文面は元の単語
#[derive(Debug, Clone)]
pub struct Unknown(pub String);

/// targets_of が返す失敗: 判定できない物(記録に残して通す) / Python なら例外になる所(落ちたとして記録して通す)
#[derive(Debug, Clone)]
pub enum TErr {
    Unknown(String),
    Py(PyErr),
}
impl From<PyErr> for TErr {
    fn from(e: PyErr) -> Self {
        TErr::Py(e)
    }
}
impl From<Unknown> for TErr {
    fn from(u: Unknown) -> Self {
        TErr::Unknown(u.0)
    }
}

pub type Vars = HashMap<String, String>;

pub fn expand(val: &str, tilde: bool, ctx: &Ctx, vars: &Vars) -> Result<String, Unknown> {
    let mut v = val.to_string();
    if tilde && (v == "~" || v.starts_with("~/")) {
        v = format!("{}{}", ctx.home, slice_from(&v, 1));
    } else if tilde && v.starts_with('~') {
        return Err(Unknown(v));
    }
    // re.sub(r"\$(\w+)|\$\{(\w+)\}", rep, v)
    let s: Vec<char> = v.chars().collect();
    let n = s.len();
    let mut out = String::new();
    let mut i = 0;
    while i < n {
        if s[i] == '$' && i + 1 < n {
            let mut name: Option<(String, usize)> = None;
            if is_word(s[i + 1]) {
                let mut k = i + 1;
                while k < n && is_word(s[k]) {
                    k += 1;
                }
                name = Some((s[i + 1..k].iter().collect(), k));
            } else if s[i + 1] == '{' {
                let mut k = i + 2;
                while k < n && is_word(s[k]) {
                    k += 1;
                }
                if k > i + 2 && k < n && s[k] == '}' {
                    name = Some((s[i + 2..k].iter().collect(), k + 1));
                }
            }
            if let Some((nm, end)) = name {
                if nm == "HOME" {
                    out.push_str(&ctx.home);
                } else if let Some(x) = vars.get(&nm) {
                    out.push_str(x);
                } else if nm == "TMPDIR" && ctx.tmpdir.is_some() {
                    out.push_str(ctx.tmpdir.as_deref().unwrap());
                } else {
                    return Err(Unknown(s[i..end].iter().collect()));
                }
                i = end;
                continue;
            }
        }
        out.push(s[i]);
        i += 1;
    }
    // re.search(r"\$[\d?$!@*#-]|\$\(|\$\{|\$$", v)
    let t: Vec<char> = out.chars().collect();
    let m = t.len();
    for i in 0..m {
        if t[i] != '$' {
            continue;
        }
        if i + 1 < m {
            let c = t[i + 1];
            if is_decimal(c) || matches!(c, '?' | '$' | '!' | '@' | '*' | '#' | '-' | '(' | '{') {
                return Err(Unknown(out));
            }
        }
        if i + 1 == m || (i + 2 == m && t[i + 1] == '\n') {
            return Err(Unknown(out));
        }
    }
    Ok(out.replace('\0', "$"))
}

/// オプションを除いた引数の一覧と、オプションが取った値の一覧。
pub fn operands(args: &[String], with_arg: &[&str]) -> (Vec<String>, Vec<String>) {
    let mut ops = vec![];
    let mut vals = vec![];
    let mut skip = false;
    let mut dd = false;
    for a in args {
        if skip {
            vals.push(a.clone());
            skip = false;
            continue;
        }
        if dd || !a.starts_with('-') || a == "-" {
            ops.push(a.clone());
            continue;
        }
        if a == "--" {
            dd = true;
            continue;
        }
        if with_arg.contains(&a.as_str()) {
            skip = true;
        } else if let Some((l, r)) = a.split_once('=') {
            if with_arg.contains(&l) {
                vals.push(r.to_string());
            }
        }
    }
    (ops, vals)
}

const T_VAL_LONG: [&str; 5] = ["--suffix", "--mode", "--owner", "--group", "--strip-program"];
const T_NOVAL_LONG: &[&str] = &[
    "--strip", "--strip-trailing-slashes", "--symbolic", "--symbolic-link", "--sparse", "--compare", "--context", "--debug", "--directory", "--no-target-directory", "--preserve-timestamps",
    "--verbose", "--backup", "--no-dereference", "--no-clobber", "--dereference", "--preserve", "--parents", "--recursive", "--force", "--interactive", "--link", "--logical", "--physical",
    "--relative", "--update", "--one-file-system", "--archive", "--attributes-only", "--copy-contents", "--remove-destination", "--reflink", "--keep-directory-symlink", "--exchange", "--no-copy",
    "--no-preserve", "--help", "--version",
];

fn noval_long(name: &str) -> bool {
    T_NOVAL_LONG.iter().any(|l| l.starts_with(name))
}

/// cp・mv・ln・install の「先のフォルダ」の書き方を -t 値 の1通りにそろえる。返すのは (そろえた引数, -t の値だけ)
pub fn norm_t(args: &[String], cmd: &str) -> (Vec<String>, Vec<String>) {
    let vs: &str = match cmd {
        "cp" | "mv" | "ln" => "S",
        "install" => "mogSBfNMT",
        _ => "",
    };
    let mut out: Vec<String> = vec![];
    let mut dd = false;
    let mut skip = false;
    let mut tg: Vec<String> = vec![];
    let mut take = false;
    for a in args {
        if take {
            tg.push(a.clone());
            out.push(a.clone());
            take = false;
            continue;
        }
        if skip {
            out.push("--\x02".to_string());
            skip = false;
            continue;
        }
        if dd || a == "-" || !a.starts_with('-') {
            out.push(a.clone());
            continue;
        }
        if a == "--" {
            dd = true;
            out.push(a.clone());
            continue;
        }
        if a.starts_with("--") {
            let (name, eq, val) = match a.split_once('=') {
                Some((l, r)) => (l, true, r),
                None => (a.as_str(), false, ""),
            };
            if name.chars().count() >= 3 && "--target-directory".starts_with(name) {
                if eq {
                    out.push("-t".into());
                    out.push(val.to_string());
                    tg.push(val.to_string());
                } else {
                    out.push("-t".into());
                    take = true;
                }
                continue;
            }
            if !eq && name.chars().count() >= 3 && (T_VAL_LONG.contains(&name) || (T_VAL_LONG.iter().any(|l| l.starts_with(name)) && !noval_long(name))) {
                skip = true;
            }
            out.push(a.clone());
            continue;
        }
        let ch: Vec<char> = a.chars().collect();
        let mut k: Option<usize> = None;
        for (idx, c) in ch.iter().enumerate().skip(1) {
            if *c == 't' {
                k = Some(idx);
                break;
            }
            if vs.contains(*c) {
                if idx == ch.len() - 1 {
                    skip = true;
                }
                break;
            }
        }
        let k = match k {
            None => {
                out.push(a.clone());
                continue;
            }
            Some(k) => k,
        };
        if k > 1 {
            out.push(slice_to(a, k).to_string());
        }
        out.push("-t".into());
        let rest = slice_from(a, k + 1);
        if !rest.is_empty() {
            out.push(rest.to_string());
            tg.push(rest.to_string());
        } else {
            take = true;
        }
    }
    (out, tg)
}

/// --target-directory=~/x の ~ は、シェルの設定でホームに展開されるので、外として見る(止める側に倒す)。
pub fn tilde_t(tg: &[String], ctx: &Ctx) -> Vec<String> {
    tg.iter().map(|x| if x == "~" || x.starts_with("~/") { format!("{}{}", ctx.home, slice_from(x, 1)) } else { x.clone() }).collect()
}
