//! 入力 → 判定 → 記録 → 終了コード(Python 版の log・run)。
//! 目次: log(止めた記録 blocked.jsonl) / run
use crate::ctx::{iso_seconds, Ctx};
use crate::decide::{decide, message};
use crate::pyjson::{dumps_row, loads, Json, Out};
use crate::pypath::{dirname, pth, realpath, PyErr};
use crate::pystr::head_chars;
use std::io::Write;

/// UTF-8 でないバイトの置き換え文字(pypath の ESC_BASE 以降)は、記録には U+FFFD として書く
fn lossy(s: &str) -> String {
    s.chars().map(|c| if (c as u32) >= 0x10FF80 { '\u{FFFD}' } else { c }).collect()
}

fn log(ctx: &Ctx, row: Vec<(&str, Out)>) {
    let _ = (|| -> Option<()> {
        let parent = dirname(&ctx.log);
        let p = pth(&ctx.log);
        let w = realpath(&ctx.work).ok()?;
        let d = realpath(&parent).ok()?;
        let wp = format!("{}/", w.trim_end_matches('/'));
        if !(d == w || d.starts_with(&wp)) {
            return None; // 記録の置き場がリンクなどでプロジェクトの外へ出るなら書かない
        }
        std::fs::create_dir_all(pth(&parent)).ok()?;
        if let Ok(m) = std::fs::symlink_metadata(&p) {
            if m.file_type().is_symlink() {
                return None; // 記録の名前そのものがリンクなら、行き先がプロジェクトの中でも書かない(別のファイルへ追記し、権限まで変えてしまうため)
            }
        }
        if let Ok(m) = std::fs::metadata(&p) {
            if !m.is_file() {
                return None; // 名前付きパイプなどは開かない(開くと待ち続けるため)
            }
            if nlink(&m) > 1 {
                return None; // ハードリンクの記録は、外の名前からも同じ中身が見えるので書かない
            }
        }
        let mut full: Vec<(&str, Out)> = vec![("time", Out::S(iso_seconds(&ctx.now)))];
        full.extend(row);
        let mut oo = std::fs::OpenOptions::new();
        oo.append(true).create(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            oo.mode(0o600); // 新しく作る記録は、持ち主だけが読める(コマンドの文が入りうるため)
            oo.custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW); // 確かめた後に名前付きパイプやリンクへ差し替えられても、開くところで待たず・リンクを辿らない
        }
        let mut f = oo.open(&p).ok()?;
        // 開いたファイルそのものを確かめる(開く前の確認と入れ替えられても、ここで見つかる)
        let m = f.metadata().ok()?;
        if !m.is_file() || nlink(&m) > 1 {
            return None;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if m.permissions().mode() & 0o077 != 0 {
                // 前から有る記録が、ほかの人に読める権限なら 0600 に直す。直せなければ(持ち主でないなど)書かない
                f.set_permissions(std::fs::Permissions::from_mode(0o600)).ok()?;
            }
        }
        f.write_all(lossy(&format!("{}\n", dumps_row(&full))).as_bytes()).ok()
    })();
}

#[cfg(unix)]
fn nlink(m: &std::fs::Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt;
    m.nlink()
}
#[cfg(not(unix))]
fn nlink(_m: &std::fs::Metadata) -> u64 {
    1
}

/// 判定に使う項目(書き先・コマンド・cwd)のどこかの文字列に U+10FF80〜U+10FFFF があるか。
/// 書く本文(content・old_string など)は判定に使わないので見ない(本文にあっても、書き先の判定は止めない)
fn has_reserved_in_decision_fields(payload: &Json) -> bool {
    if payload.get("cwd").is_some_and(has_reserved) {
        return true;
    }
    let ti = match payload.get("tool_input") {
        Some(ti) if ti.is_dict() => ti,
        Some(ti) => return has_reserved(ti), // 辞書でない形はそのまま調べる(取り違えを避ける)
        None => return false,
    };
    ["file_path", "notebook_path", "command"].iter().any(|k| ti.get(k).is_some_and(has_reserved))
}

/// 入力のどこかの文字列に U+10FF80〜U+10FFFF があるか
fn has_reserved(j: &Json) -> bool {
    let bad = |s: &str| s.chars().any(|c| (c as u32) >= 0x10FF80);
    match j {
        Json::Str(s) => bad(s),
        Json::Arr(a) => a.iter().any(has_reserved),
        Json::Obj(o) => o.iter().any(|(k, v)| bad(k) || has_reserved(v)),
        _ => false,
    }
}

fn s_of(j: Option<&Json>) -> String {
    match j {
        Some(x) if x.truthy() => x.py_str(),
        _ => String::new(),
    }
}
/// str((payload.get("tool_input") or {}).get("command") or "")
fn command_of(payload: &Json) -> Result<String, PyErr> {
    match payload.get("tool_input") {
        Some(ti) if ti.truthy() => {
            if !ti.is_dict() {
                return Err(PyErr::new("AttributeError", format!("'{}' object has no attribute 'get'", ti.type_name())));
            }
            Ok(s_of(ti.get("command")))
        }
        _ => Ok(String::new()),
    }
}

fn run_inner(raw: &str, ctx: &Ctx) -> Result<(i32, String), PyErr> {
    let payload = loads(raw, 993)?;
    if !payload.is_dict() {
        return Err(PyErr::new("ValueError", "JSON が辞書でない"));
    }
    if has_reserved_in_decision_fields(&payload) {
        // 内部でバイトの置き換えに使う文字(U+10FF80 以降)が入力に最初から有る: 取り違えるので、判定できない物として通す
        let cmd = head_chars(&command_of(&payload)?, 300);
        let tool = match payload.get("tool_name") {
            Some(Json::Str(s)) => s.clone(),
            _ => String::new(),
        };
        log(
            ctx,
            vec![
                ("result", Out::S("allowed (undecidable)".into())),
                ("tool", Out::S(tool)),
                ("unknown", Out::L(vec!["input contains a reserved character (U+10FF80-U+10FFFF) / 予約している文字が入力に入っている".to_string()])),
                ("command", Out::S(cmd)),
            ],
        );
        return Ok((0, String::new()));
    }
    let (vio, unk) = decide(&payload, ctx)?;
    let tool = match payload.get("tool_name") {
        Some(Json::Str(s)) => s.clone(),
        _ => String::new(),
    };
    if !vio.is_empty() {
        for v in &vio {
            let cmd = head_chars(&command_of(&payload)?, 300);
            let sid = head_chars(&s_of(payload.get("session_id")), 40);
            log(
                ctx,
                vec![
                    ("result", Out::S("blocked".into())),
                    ("tool", Out::S(tool.clone())),
                    ("op", Out::S(v.op.clone())),
                    ("path", Out::S(v.rp.clone())),
                    ("raw", Out::S(head_chars(&v.raw, 200))),
                    ("command", Out::S(cmd)),
                    ("session", Out::S(sid)),
                ],
            );
        }
        let more = if vio.len() > 1 { format!("\n(ほかにも外を触る先が {} 件あります)", vio.len() - 1) } else { String::new() };
        return Ok((2, format!("{}{}", message(&vio[0]), more)));
    }
    if !unk.is_empty() {
        let cmd = head_chars(&command_of(&payload)?, 300);
        log(
            ctx,
            vec![
                ("result", Out::S("allowed (undecidable)".into())),
                ("tool", Out::S(tool)),
                ("unknown", Out::L(unk.iter().take(3).cloned().collect())),
                ("command", Out::S(cmd)),
            ],
        );
    }
    Ok((0, String::new()))
}

/// (終了コード, 標準エラーの文)。どんな入力でも落ちない(落ちたら通して記録)。
pub fn run(raw: &str, ctx: &Ctx) -> (i32, String) {
    match run_inner(raw, ctx) {
        Ok(r) => r,
        Err(e) => {
            log(
                ctx,
                vec![
                    ("result", Out::S("crashed (allowed)".into())),
                    ("reason", Out::S(head_chars(&format!("{}: {}", e.kind, e.msg), 200))),
                    ("input", Out::S(head_chars(raw, 200))),
                ],
            );
            (0, String::new())
        }
    }
}
