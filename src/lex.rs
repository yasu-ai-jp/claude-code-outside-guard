//! コマンドの文の分け方(Python 版の strip_heredocs・lex・segments)。
//! 目次: strip_heredocs / lex / segments
use crate::pystr::{is_space, is_word, isdigit, strip};

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Word(String, bool), // (値, チルダ可)
    Op(String),
}
pub type Word = (String, bool);
pub type Seg = (Vec<Word>, Vec<Word>); // (単語, リダイレクトの先)

const OPS: [&str; 19] = ["&>>", "<<<", ">>", "&>", "&&", "||", ";;", "|&", ">|", ">&", "<&", "<<", "<", ">", ";", "|", "&", "(", ")"];

fn starts_at(s: &[char], i: usize, lit: &str) -> bool {
    for (k, c) in (i..).zip(lit.chars()) {
        if k >= s.len() || s[k] != c {
            return false;
        }
    }
    true
}

/// 1行から heredoc の終わりの印を集める(`(?<!<)<<-?\s*(['"]?)(\w+)\1` の finditer と同じ)
fn heredoc_marks(ln: &str) -> Vec<String> {
    let s: Vec<char> = ln.chars().collect();
    let n = s.len();
    let mut out = vec![];
    let mut i = 0;
    while i + 1 < n {
        if s[i] == '<' && s[i + 1] == '<' && (i == 0 || s[i - 1] != '<') {
            let mut j = i + 2;
            if j < n && s[j] == '-' {
                j += 1;
            }
            while j < n && is_space(s[j]) {
                j += 1;
            }
            let q = if j < n && (s[j] == '\'' || s[j] == '"') { Some(s[j]) } else { None };
            let mut k = j + usize::from(q.is_some());
            let st = k;
            while k < n && is_word(s[k]) {
                k += 1;
            }
            let ok = k > st && (q.is_none() || (k < n && Some(s[k]) == q));
            if ok {
                out.push(s[st..k].iter().collect());
                i = k + usize::from(q.is_some());
                continue;
            }
        }
        i += 1;
    }
    out
}

pub fn strip_heredocs(s: &str) -> String {
    let mut out: Vec<&str> = vec![];
    let mut end: Vec<String> = vec![];
    for ln in s.split('\n') {
        if !end.is_empty() {
            if strip(ln) == end[0] {
                end.remove(0);
            }
            continue;
        }
        out.push(ln);
        for m in heredoc_marks(ln) {
            end.push(m);
        }
    }
    out.join("\n")
}

/// 引用符が閉じていないときは Err(文面)
#[allow(unused_assignments)]
pub fn lex(s: &str) -> Result<Vec<Tok>, &'static str> {
    let s: Vec<char> = s.chars().collect();
    let n = s.len();
    let mut toks: Vec<Tok> = vec![];
    let mut i = 0;
    let mut w = String::new();
    let mut has = false;
    let mut tilde = false;
    macro_rules! flush {
        () => {
            if has {
                toks.push(Tok::Word(std::mem::take(&mut w), tilde));
            }
            w.clear();
            has = false;
            tilde = false;
        };
    }
    while i < n {
        let c = s[i];
        if c == '\\' {
            if i + 1 < n {
                if s[i + 1] != '\n' {
                    w.push(if s[i + 1] == '$' { '\0' } else { s[i + 1] });
                    has = true;
                }
                i += 2;
                continue;
            }
            i += 1;
            continue;
        }
        if c == '\'' {
            let j = match s[i + 1..].iter().position(|x| *x == '\'') {
                Some(p) => i + 1 + p,
                None => return Err("閉じていない '"),
            };
            for x in &s[i + 1..j] {
                w.push(if *x == '$' { '\0' } else { *x });
            }
            has = true;
            i = j + 1;
            continue;
        }
        if c == '"' {
            let mut j = i + 1;
            let mut buf = String::new();
            while j < n && s[j] != '"' {
                if s[j] == '\\' && j + 1 < n && matches!(s[j + 1], '"' | '\\' | '$' | '`') {
                    buf.push(if s[j + 1] == '$' { '\0' } else { s[j + 1] });
                    j += 2;
                    continue;
                }
                buf.push(s[j]);
                j += 1;
            }
            if j >= n {
                return Err("閉じていない \"");
            }
            w.push_str(&buf);
            has = true;
            i = j + 1;
            continue;
        }
        if c == ' ' || c == '\t' {
            flush!();
            i += 1;
            continue;
        }
        if c == '\n' {
            flush!();
            toks.push(Tok::Op("\n".into()));
            i += 1;
            continue;
        }
        if c == '#' && !has {
            while i < n && s[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '`' {
            flush!();
            toks.push(Tok::Op(";".into()));
            i += 1;
            continue;
        }
        if let Some(op) = OPS.iter().find(|o| starts_at(&s, i, o)) {
            if has && isdigit(&w) && matches!(op.chars().next(), Some('<') | Some('>')) {
                w.clear();
                has = false; // 2>file の 2
            } else {
                flush!();
            }
            toks.push(Tok::Op((*op).to_string()));
            i += op.chars().count();
            continue;
        }
        if !has && c == '~' {
            tilde = true;
        }
        w.push(c);
        has = true;
        i += 1;
    }
    flush!();
    Ok(toks)
}

fn is_ctrl(v: &str) -> bool {
    matches!(v, "&&" | "||" | ";" | ";;" | "|" | "|&" | "&" | "(" | ")" | "\n")
}

pub fn segments(toks: &[Tok]) -> Vec<Seg> {
    let mut segs: Vec<Seg> = vec![];
    let mut words: Vec<Word> = vec![];
    let mut reds: Vec<Word> = vec![];
    let mut i = 0;
    while i < toks.len() {
        match &toks[i] {
            Tok::Op(v) if is_ctrl(v) => {
                if !words.is_empty() || !reds.is_empty() {
                    segs.push((std::mem::take(&mut words), std::mem::take(&mut reds)));
                }
                words = vec![];
                reds = vec![];
                if v == "(" || v == ")" {
                    segs.push((vec![(format!("\x02{}", v), false)], vec![]));
                }
            }
            Tok::Op(v) if matches!(v.as_str(), ">" | ">>" | ">|" | "&>" | "&>>") || v == ">&" => {
                if let Some(Tok::Word(nv, t)) = toks.get(i + 1) {
                    if !(v == ">&" && (isdigit(nv) || nv == "-")) {
                        reds.push((nv.clone(), *t));
                    }
                    i += 1;
                }
            }
            Tok::Op(v) if matches!(v.as_str(), "<" | "<<" | "<<<" | "<&") => {
                if let Some(Tok::Word(..)) = toks.get(i + 1) {
                    i += 1;
                }
            }
            Tok::Word(v, t) => words.push((v.clone(), *t)),
            _ => {}
        }
        i += 1;
    }
    if !words.is_empty() || !reds.is_empty() {
        segs.push((words, reds));
    }
    segs
}
