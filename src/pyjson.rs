//! Python の json モジュール(json.loads・json.dumps)と同じ読み方・書き方。
//! 読み方は Python と同じく、NaN・Infinity・-Infinity を通し、制御文字入りの文字列・BOM・余りのデータは断る。
//! 失敗の文面も Python と同じ(記録に「JSONDecodeError: Expecting value: line 1 column 1 (char 0)」のように残るため)。
//! 目次: Json / 読む(loads) / 書く(dumps・dumps_ascii) / str()・repr()・真偽
//! 既知の差:対になっていない半端なサロゲート(\ud800 など)は U+FFFD に置き換える(Rust の文字列に入らないため)。
use crate::pypath::PyErr;
use crate::pystr::{repr_float, repr_str};

#[derive(Debug, Clone)]
pub enum Json {
    Null,
    Bool(bool),
    Int(String), // 10進の桁(-0 は 0)
    Float(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    /// dict.get(key)(dict でなければ None)
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(v) => v.iter().find(|(k, _)| k == key).map(|(_, x)| x),
            _ => None,
        }
    }
    /// Python の真偽(空・0・None・False は偽)
    pub fn truthy(&self) -> bool {
        match self {
            Json::Null => false,
            Json::Bool(b) => *b,
            Json::Int(s) => s != "0",
            Json::Float(f) => *f != 0.0,
            Json::Str(s) => !s.is_empty(),
            Json::Arr(a) => !a.is_empty(),
            Json::Obj(o) => !o.is_empty(),
        }
    }
    /// type(x).__name__
    pub fn type_name(&self) -> &'static str {
        match self {
            Json::Null => "NoneType",
            Json::Bool(_) => "bool",
            Json::Int(_) => "int",
            Json::Float(_) => "float",
            Json::Str(_) => "str",
            Json::Arr(_) => "list",
            Json::Obj(_) => "dict",
        }
    }
    pub fn is_dict(&self) -> bool {
        matches!(self, Json::Obj(_))
    }
    /// Python の repr(x)
    pub fn repr(&self) -> String {
        match self {
            Json::Null => "None".into(),
            Json::Bool(true) => "True".into(),
            Json::Bool(false) => "False".into(),
            Json::Int(s) => s.clone(),
            Json::Float(f) => repr_float(*f),
            Json::Str(s) => repr_str(s),
            Json::Arr(a) => format!("[{}]", a.iter().map(|x| x.repr()).collect::<Vec<_>>().join(", ")),
            Json::Obj(o) => format!("{{{}}}", o.iter().map(|(k, v)| format!("{}: {}", repr_str(k), v.repr())).collect::<Vec<_>>().join(", ")),
        }
    }
    /// Python の str(x)(文字列はそのまま)
    pub fn py_str(&self) -> String {
        match self {
            Json::Str(s) => s.clone(),
            other => other.repr(),
        }
    }
}

// ---------- 読む ----------
struct P<'a> {
    s: &'a [char],
    max_depth: usize,
}

fn err_at(msg: &str, s: &[char], pos: usize) -> PyErr {
    let mut line = 1;
    let mut last_nl: Option<usize> = None;
    for (i, c) in s.iter().take(pos).enumerate() {
        if *c == '\n' {
            line += 1;
            last_nl = Some(i);
        }
    }
    let col = match last_nl {
        Some(i) => pos - i,
        None => pos + 1,
    };
    PyErr::new("JSONDecodeError", format!("{}: line {} column {} (char {})", msg, line, col, pos))
}

/// 値を1つ読む。Err(None) は「ここに値が無い」(Expecting value)
enum E {
    Stop(usize),
    Fail(PyErr),
}
impl From<PyErr> for E {
    fn from(e: PyErr) -> Self {
        E::Fail(e)
    }
}

impl<'a> P<'a> {
    fn ws(&self, mut i: usize) -> usize {
        while i < self.s.len() && matches!(self.s[i], ' ' | '\t' | '\n' | '\r') {
            i += 1;
        }
        i
    }
    fn at(&self, i: usize) -> Option<char> {
        self.s.get(i).copied()
    }
    fn starts(&self, i: usize, lit: &str) -> bool {
        let l: Vec<char> = lit.chars().collect();
        self.s.len() >= i + l.len() && self.s[i..i + l.len()] == l[..]
    }
    fn string(&self, begin: usize) -> Result<(String, usize), E> {
        // begin は開きの " の位置。Python の scanstring(strict)と同じ
        let s = self.s;
        let len = s.len();
        let mut end = begin + 1;
        let mut out = String::new();
        loop {
            let mut next = end;
            while next < len {
                let c = s[next];
                if c == '"' || c == '\\' {
                    break;
                }
                if (c as u32) <= 0x1f {
                    return Err(E::Fail(err_at("Invalid control character at", s, next)));
                }
                next += 1;
            }
            if next >= len {
                return Err(E::Fail(err_at("Unterminated string starting at", s, begin)));
            }
            out.extend(&s[end..next]);
            let c = s[next];
            next += 1;
            if c == '"' {
                return Ok((out, next));
            }
            // バックスラッシュ
            if next >= len {
                return Err(E::Fail(err_at("Unterminated string starting at", s, begin)));
            }
            let c = s[next];
            if c != 'u' {
                end = next + 1;
                let r = match c {
                    '"' => '"',
                    '\\' => '\\',
                    '/' => '/',
                    'b' => '\u{8}',
                    'f' => '\u{c}',
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    _ => return Err(E::Fail(err_at("Invalid \\escape", s, end - 2))),
                };
                out.push(r);
            } else {
                next += 1;
                end = next + 4;
                if end >= len {
                    return Err(E::Fail(err_at("Invalid \\uXXXX escape", s, next - 1)));
                }
                let hex4 = |from: usize| -> Option<u32> {
                    let mut v = 0u32;
                    for c in &s[from..from + 4] {
                        v = (v << 4) | c.to_digit(16)?;
                    }
                    Some(v)
                };
                let mut cp = match hex4(next) {
                    Some(v) => v,
                    None => return Err(E::Fail(err_at("Invalid \\uXXXX escape", s, end - 5))),
                };
                if (0xD800..0xDC00).contains(&cp) && end + 6 < len && s[end] == '\\' && s[end + 1] == 'u' {
                    match hex4(end + 2) {
                        Some(c2) => {
                            if (0xDC00..0xE000).contains(&c2) {
                                cp = 0x10000 + ((cp - 0xD800) << 10) + (c2 - 0xDC00);
                                end += 6;
                            }
                        }
                        None => return Err(E::Fail(err_at("Invalid \\uXXXX escape", s, end + 1))),
                    }
                }
                out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
            }
        }
    }
    fn number(&self, start: usize) -> Result<(Json, usize), E> {
        let s = self.s;
        let len = s.len();
        let digit = |i: usize| s.get(i).is_some_and(|c| c.is_ascii_digit());
        let mut idx = start;
        if s[idx] == '-' {
            idx += 1;
            if idx >= len {
                return Err(E::Stop(start));
            }
        }
        if matches!(s[idx], '1'..='9') {
            idx += 1;
            while digit(idx) {
                idx += 1;
            }
        } else if s[idx] == '0' {
            idx += 1;
        } else {
            return Err(E::Stop(start));
        }
        let mut is_float = false;
        let end_idx = len - 1;
        if idx < end_idx && s[idx] == '.' && digit(idx + 1) {
            is_float = true;
            idx += 1;
            while digit(idx) {
                idx += 1;
            }
        }
        if idx < end_idx && (s[idx] == 'e' || s[idx] == 'E') {
            let e_start = idx;
            idx += 1;
            if idx < end_idx && (s[idx] == '-' || s[idx] == '+') {
                idx += 1;
            }
            while digit(idx) {
                idx += 1;
            }
            if s[idx - 1].is_ascii_digit() {
                is_float = true;
            } else {
                idx = e_start;
            }
        }
        let text: String = s[start..idx].iter().collect();
        if is_float {
            let f: f64 = text.parse().unwrap_or(f64::NAN);
            Ok((Json::Float(f), idx))
        } else {
            let t = if text == "-0" { "0".to_string() } else { text };
            Ok((Json::Int(t), idx))
        }
    }
    fn value(&self, idx: usize, depth: usize) -> Result<(Json, usize), E> {
        let c = match self.at(idx) {
            Some(c) => c,
            None => return Err(E::Stop(idx)),
        };
        match c {
            '"' => {
                let (st, e) = self.string(idx)?;
                Ok((Json::Str(st), e))
            }
            '{' => self.object(idx, depth),
            '[' => self.array(idx, depth),
            'n' if self.starts(idx, "null") => Ok((Json::Null, idx + 4)),
            't' if self.starts(idx, "true") => Ok((Json::Bool(true), idx + 4)),
            'f' if self.starts(idx, "false") => Ok((Json::Bool(false), idx + 5)),
            'N' if self.starts(idx, "NaN") => Ok((Json::Float(f64::NAN), idx + 3)),
            'I' if self.starts(idx, "Infinity") => Ok((Json::Float(f64::INFINITY), idx + 8)),
            '-' if self.starts(idx, "-Infinity") => Ok((Json::Float(f64::NEG_INFINITY), idx + 9)),
            '-' | '0'..='9' => self.number(idx),
            _ => Err(E::Stop(idx)),
        }
    }
    fn enter(&self, depth: usize, what: &str) -> Result<(), E> {
        if depth + 1 > self.max_depth {
            return Err(E::Fail(PyErr::new("RecursionError", format!("maximum recursion depth exceeded while decoding a JSON {} from a unicode string", what))));
        }
        Ok(())
    }
    fn object(&self, start: usize, depth: usize) -> Result<(Json, usize), E> {
        self.enter(depth, "object")?;
        let mut idx = self.ws(start + 1);
        let mut out: Vec<(String, Json)> = vec![];
        if self.at(idx) == Some('}') {
            return Ok((Json::Obj(out), idx + 1));
        }
        loop {
            if self.at(idx) != Some('"') {
                return Err(E::Fail(err_at("Expecting property name enclosed in double quotes", self.s, idx)));
            }
            let (key, e) = self.string(idx)?;
            idx = self.ws(e);
            if self.at(idx) != Some(':') {
                return Err(E::Fail(err_at("Expecting ':' delimiter", self.s, idx)));
            }
            idx = self.ws(idx + 1);
            let (val, e) = self.value(idx, depth + 1)?;
            match out.iter_mut().find(|(k, _)| *k == key) {
                Some(slot) => slot.1 = val,
                None => out.push((key, val)),
            }
            idx = self.ws(e);
            match self.at(idx) {
                Some('}') => return Ok((Json::Obj(out), idx + 1)),
                Some(',') => {}
                _ => return Err(E::Fail(err_at("Expecting ',' delimiter", self.s, idx))),
            }
            idx = self.ws(idx + 1);
        }
    }
    fn array(&self, start: usize, depth: usize) -> Result<(Json, usize), E> {
        self.enter(depth, "array")?;
        let mut idx = self.ws(start + 1);
        let mut out = vec![];
        if self.at(idx) == Some(']') {
            return Ok((Json::Arr(out), idx + 1));
        }
        loop {
            let (val, e) = self.value(idx, depth + 1)?;
            out.push(val);
            idx = self.ws(e);
            match self.at(idx) {
                Some(']') => return Ok((Json::Arr(out), idx + 1)),
                Some(',') => {}
                _ => return Err(E::Fail(err_at("Expecting ',' delimiter", self.s, idx))),
            }
            idx = self.ws(idx + 1);
        }
    }
}

/// json.loads(s)。`max_depth` は入れ子の上限(これを超えると Python と同じ RecursionError)
pub fn loads(text: &str, max_depth: usize) -> Result<Json, PyErr> {
    let chars: Vec<char> = text.chars().collect();
    if chars.first() == Some(&'\u{feff}') {
        return Err(err_at("Unexpected UTF-8 BOM (decode using utf-8-sig)", &chars, 0));
    }
    let p = P { s: &chars, max_depth };
    let idx = p.ws(0);
    match p.value(idx, 0) {
        Ok((v, end)) => {
            let end = p.ws(end);
            if end != chars.len() {
                return Err(err_at("Extra data", &chars, end));
            }
            Ok(v)
        }
        Err(E::Stop(pos)) => Err(err_at("Expecting value", &chars, pos)),
        Err(E::Fail(e)) => Err(e),
    }
}

// ---------- 書く ----------
fn esc(s: &str, ascii: bool, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c if ascii && !c.is_ascii() => {
                let n = c as u32;
                if n > 0xffff {
                    let v = n - 0x10000;
                    out.push_str(&format!("\\u{:04x}\\u{:04x}", 0xd800 + (v >> 10), 0xdc00 + (v & 0x3ff)));
                } else {
                    out.push_str(&format!("\\u{:04x}", n));
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// 記録に書く値(文字列と文字列の並びだけ)
pub enum Out {
    S(String),
    L(Vec<String>),
}

/// json.dumps(辞書, ensure_ascii=False) の1行(区切りは ", " と ": ")
pub fn dumps_row(row: &[(&str, Out)]) -> String {
    let mut s = String::from("{");
    for (i, (k, v)) in row.iter().enumerate() {
        if i > 0 {
            s.push_str(", ");
        }
        esc(k, false, &mut s);
        s.push_str(": ");
        match v {
            Out::S(x) => esc(x, false, &mut s),
            Out::L(l) => {
                s.push('[');
                for (j, x) in l.iter().enumerate() {
                    if j > 0 {
                        s.push_str(", ");
                    }
                    esc(x, false, &mut s);
                }
                s.push(']');
            }
        }
    }
    s.push('}');
    s
}

/// `--check` が作る入力: json.dumps({"tool_name": "Bash", "tool_input": {"command": cmd}, "cwd": cwd})(ensure_ascii=True)
pub fn dumps_check_payload(cmd: &str, cwd: &str) -> String {
    let mut s = String::from("{\"tool_name\": \"Bash\", \"tool_input\": {\"command\": ");
    esc(cmd, true, &mut s);
    s.push_str("}, \"cwd\": ");
    esc(cwd, true, &mut s);
    s.push('}');
    s
}

/// ensure_ascii=False の文字列1つ(試験の入力づくり用)
pub fn quote(s: &str) -> String {
    let mut o = String::new();
    esc(s, false, &mut o);
    o
}

/// ensure_ascii=True の文字列1つ(json.dumps の既定)
pub fn quote_ascii(s: &str) -> String {
    let mut o = String::new();
    esc(s, true, &mut o);
    o
}
