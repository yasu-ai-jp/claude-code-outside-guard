//! Python 3.10 の posixpath(split・join・normpath・realpath・abspath)を、文字列のまま写した物。
//! 目次: 失敗の型 / split・join・basename・dirname / normpath / abspath / realpath(リンクを解く)
use std::collections::HashMap;

/// Python なら例外になる所(`run` が受けて「落ちた(通した)」と記録する)。型名と文面は Python の物。
#[derive(Debug, Clone)]
pub struct PyErr {
    pub kind: &'static str,
    pub msg: String,
}
impl PyErr {
    pub fn new(kind: &'static str, msg: impl Into<String>) -> Self {
        PyErr { kind, msg: msg.into() }
    }
}

// ---------- OS の名前(UTF-8 でないバイト列も含む)と文字列の行き来 ----------
// UTF-8 として読めないバイトは、1バイトずつ U+10FF80〜U+10FFFF の文字に置き換えて文字列に入れ(Python の surrogateescape と同じ考え方)、
// ファイルを開く・調べるときに元のバイトへ戻す。リンク先やパスの名前が変わらないので、続きのリンクを見落とさない。
// 代償: 本物の U+10FF80〜U+10FFFF(私用面の末尾)の文字は、パスの中ではバイトとして扱われる。
const ESC_BASE: u32 = 0x10FF80;

#[cfg(unix)]
pub fn os_to_string(s: &std::ffi::OsStr) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut rest = s.as_bytes();
    let mut out = String::new();
    while !rest.is_empty() {
        match std::str::from_utf8(rest) {
            Ok(v) => {
                out.push_str(v);
                break;
            }
            Err(e) => {
                let ok = e.valid_up_to();
                out.push_str(std::str::from_utf8(&rest[..ok]).unwrap());
                let bad = e.error_len().unwrap_or(rest.len() - ok);
                for b in &rest[ok..ok + bad] {
                    out.push(char::from_u32(ESC_BASE + (*b as u32).saturating_sub(0x80)).unwrap());
                }
                rest = &rest[ok + bad..];
            }
        }
    }
    out
}
#[cfg(not(unix))]
pub fn os_to_string(s: &std::ffi::OsStr) -> String {
    s.to_string_lossy().to_string()
}

/// 文字列 → 元のバイト列(置き換えた文字はバイトに戻す)
pub fn to_bytes(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    for c in s.chars() {
        if (c as u32) >= ESC_BASE {
            out.push((0x80 + (c as u32 - ESC_BASE)) as u8);
        } else {
            let mut b = [0u8; 4];
            out.extend_from_slice(c.encode_utf8(&mut b).as_bytes());
        }
    }
    out
}
#[cfg(unix)]
pub fn string_to_os(s: &str) -> std::ffi::OsString {
    use std::os::unix::ffi::OsStringExt;
    std::ffi::OsString::from_vec(to_bytes(s))
}
#[cfg(not(unix))]
pub fn string_to_os(s: &str) -> std::ffi::OsString {
    std::ffi::OsString::from(s)
}
/// ファイルを調べる・開くときの道
pub fn pth(s: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(string_to_os(s))
}

pub fn isabs(p: &str) -> bool {
    p.starts_with('/')
}
pub fn split(p: &str) -> (String, String) {
    let i = p.rfind('/').map(|x| x + 1).unwrap_or(0);
    let (head, tail) = (&p[..i], &p[i..]);
    let mut head = head.to_string();
    if !head.is_empty() && !head.chars().all(|c| c == '/') {
        head = head.trim_end_matches('/').to_string();
    }
    (head, tail.to_string())
}
pub fn join(a: &str, b: &str) -> String {
    let mut path = a.to_string();
    if b.starts_with('/') {
        path = b.to_string();
    } else if path.is_empty() || path.ends_with('/') {
        path.push_str(b);
    } else {
        path.push('/');
        path.push_str(b);
    }
    path
}
pub fn basename(p: &str) -> &str {
    let i = p.rfind('/').map(|x| x + 1).unwrap_or(0);
    &p[i..]
}
pub fn dirname(p: &str) -> String {
    split(p).0
}
pub fn normpath(path: &str) -> String {
    if path.is_empty() {
        return ".".to_string();
    }
    let mut initial = if path.starts_with('/') { 1 } else { 0 };
    if initial == 1 && path.starts_with("//") && !path.starts_with("///") {
        initial = 2;
    }
    let mut new: Vec<&str> = Vec::new();
    for comp in path.split('/') {
        if comp.is_empty() || comp == "." {
            continue;
        }
        if comp != ".." || (initial == 0 && new.is_empty()) || new.last() == Some(&"..") {
            new.push(comp);
        } else if !new.is_empty() {
            new.pop();
        }
    }
    let mut out = new.join("/");
    if initial > 0 {
        out = format!("{}{}", "/".repeat(initial), out);
    }
    if out.is_empty() {
        ".".to_string()
    } else {
        out
    }
}
/// os.getcwd()
pub fn getcwd() -> Result<String, PyErr> {
    match std::env::current_dir() {
        Ok(c) => Ok(os_to_string(c.as_os_str())),
        Err(e) => Err(PyErr::new("FileNotFoundError", e.to_string())),
    }
}
pub fn abspath(path: &str) -> Result<String, PyErr> {
    let mut p = path.to_string();
    if !isabs(&p) {
        p = join(&getcwd()?, &p);
    }
    Ok(normpath(&p))
}
type Seen = HashMap<String, Option<String>>;
fn joinrealpath(path: &str, rest: &str, seen: &mut Seen) -> Result<(String, bool), PyErr> {
    let mut path = path.to_string();
    let mut rest = rest.to_string();
    if isabs(&rest) {
        rest = rest[1..].to_string();
        path = "/".to_string();
    }
    while !rest.is_empty() {
        let (name, r) = match rest.find('/') {
            Some(i) => (rest[..i].to_string(), rest[i + 1..].to_string()),
            None => (rest.clone(), String::new()),
        };
        rest = r;
        if name.is_empty() || name == "." {
            continue;
        }
        if name == ".." {
            if !path.is_empty() {
                let (h, t) = split(&path);
                path = h;
                if t == ".." {
                    path = join(&join(&path, ".."), "..");
                }
            } else {
                path = "..".to_string();
            }
            continue;
        }
        let newpath = join(&path, &name);
        if newpath.contains('\0') {
            return Err(PyErr::new("ValueError", "embedded null byte")); // os.lstat は OSError でなく ValueError を出す
        }
        let is_link = std::fs::symlink_metadata(pth(&newpath)).map(|m| m.file_type().is_symlink()).unwrap_or(false);
        if !is_link {
            path = newpath;
            continue;
        }
        if let Some(v) = seen.get(&newpath) {
            match v {
                Some(p) => {
                    path = p.clone();
                    continue;
                }
                None => return Ok((join(&newpath, &rest), false)),
            }
        }
        seen.insert(newpath.clone(), None);
        let target = match std::fs::read_link(pth(&newpath)) {
            Ok(t) => os_to_string(t.as_os_str()),
            Err(e) => return Err(PyErr::new("OSError", e.to_string())),
        };
        let (p2, ok) = joinrealpath(&path, &target, seen)?;
        path = p2;
        if !ok {
            return Ok((join(&path, &rest), false));
        }
        seen.insert(newpath, Some(path.clone()));
    }
    Ok((path, true))
}
/// os.path.realpath(非 strict)
pub fn realpath(filename: &str) -> Result<String, PyErr> {
    let mut seen = Seen::new();
    let (p, _) = joinrealpath("", filename, &mut seen)?;
    abspath(&p)
}
/// os.path.isdir(エラーは偽)
pub fn isdir(p: &str) -> bool {
    !p.contains('\0') && std::fs::metadata(pth(p)).map(|m| m.is_dir()).unwrap_or(false)
}
