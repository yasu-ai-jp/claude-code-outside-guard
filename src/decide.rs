//! 止めるかどうかの判定(Python 版の check_path・bash_violations・decide・message)。
//! 目次: 止める1件(Vio) / check_path / bash_violations / decide / message
use crate::ctx::Ctx;
use crate::expand::{expand, TErr, Vars};
use crate::lex::{lex, segments, strip_heredocs, Word};
use crate::permit::{permitted, under};
use crate::pyjson::Json;
use crate::pypath::{realpath, PyErr};
use crate::pystr::{dollar_end, is_word, tail1};
use crate::targets::{targets_of, Sub};

/// 止める1件。(操作, 書かれたままの先, 実パス, 期限切れで落ちたか)
#[derive(Debug, Clone)]
pub struct Vio {
    pub op: String,
    pub raw: String,
    pub rp: String,
    pub expired: bool,
}

/// Windows 形の絶対パス(`^(?:[A-Za-z]:[\\/]|\\\\|//[?.]/)`)
fn win_abs(raw: &str) -> bool {
    let c: Vec<char> = raw.chars().take(4).collect();
    if c.len() >= 3 && c[0].is_ascii_alphabetic() && c[1] == ':' && (c[2] == '\\' || c[2] == '/') {
        return true;
    }
    if c.len() >= 2 && c[0] == '\\' && c[1] == '\\' {
        return true;
    }
    c.len() >= 3 && c[0] == '/' && c[1] == '/' && (c[2] == '?' || c[2] == '.') && c.len() >= 4 && c[3] == '/'
}

/// 生の先 → 実パス。`..` は先に文字で畳まず、リンクを解いた後の場所に当てる(link/../x は link の指す先の親)
pub fn resolve(raw: &str, cwd: &str) -> Result<String, PyErr> {
    let p = if raw.starts_with('/') { raw.to_string() } else { format!("{}/{}", cwd, raw) };
    realpath(&p)
}

/// 止める理由(実パス, 期限切れか)。許す場所か・許可の一覧にあるかを見て、通すなら None
pub fn check_path(raw: &str, cwd: &str, ctx: &Ctx) -> Result<Option<(String, bool)>, PyErr> {
    if win_abs(raw) {
        return Ok(Some((raw.to_string(), false))); // Windows 形は中か外か判定できない=止める側に倒す
    }
    let rp = resolve(raw, cwd)?;
    if ctx.allow.iter().any(|a| under(&rp, a)) {
        return Ok(None);
    }
    let (ok, expired) = permitted(&rp, ctx)?;
    Ok(if ok { None } else { Some((rp, expired)) })
}

const DESTRUCTIVE: &[&str] = &["rm", "rmdir", "unlink", "mv", "rsync", "find -delete/-exec"];

/// `^\$(\w+|\{\w+\})/+$`(空の変数で / になるとはっきりしている形)
fn empty_var(b: &str) -> bool {
    let b = dollar_end(b);
    let r = match b.strip_prefix('$') {
        Some(r) => r,
        None => return false,
    };
    let c: Vec<char> = r.chars().collect();
    let mut k;
    if c.first() == Some(&'{') {
        k = 1;
        while k < c.len() && is_word(c[k]) {
            k += 1;
        }
        if k == 1 || k >= c.len() || c[k] != '}' {
            return false;
        }
        k += 1;
    } else {
        k = 0;
        while k < c.len() && is_word(c[k]) {
            k += 1;
        }
        if k == 0 {
            return false;
        }
        // \w+ は後ろの / に当たらないので最長でよい
    }
    k < c.len() && c[k..].iter().all(|x| *x == '/')
}

pub type Viols = Vec<(String, String, (String, bool))>;

/// (止める行の一覧, 判定できなかった物)
pub fn bash_violations(cmd: &str, cwd0: &str, ctx: &Ctx, vars0: Option<&Vars>, depth: usize) -> Result<(Vec<Vio>, Vec<String>), PyErr> {
    bash_violations_fb(cmd, cwd0, ctx, vars0, depth, &[])
}

/// 最初の場所が外で、そこから cd した時の「cd の前の場所」。cd が失敗してもその後ろが実行されうる(`cd x; touch f` の `;`)ので、
/// 相対の書き先は移動前の場所でも見る。最初の場所が中(許す場所)なら覚えない(中のどこで書いても止めないので)。
/// cd を重ねた途中の場所は覚えない(`cd .. && cd 中 && mkdir x` のような正しい形を止めないため)
fn remember_before_cd(fb: &mut Vec<String>, before: &str, after: &str, initial: &str, ctx: &Ctx) {
    if before != after && before == initial && !fb.iter().any(|x| x == before) {
        let real = realpath(before).unwrap_or_else(|_| before.to_string());
        if !ctx.allow.iter().any(|a| under(&real, a)) {
            fb.push(before.to_string());
        }
    }
}

fn bash_violations_fb(cmd: &str, cwd0: &str, ctx: &Ctx, vars0: Option<&Vars>, depth: usize, fb0: &[String]) -> Result<(Vec<Vio>, Vec<String>), PyErr> {
    let mut fb: Vec<String> = fb0.to_vec();
    let mut out: Vec<Vio> = vec![];
    let mut unknown: Vec<String> = vec![];
    let toks = match lex(&strip_heredocs(cmd)) {
        Ok(t) => t,
        Err(_) => return Ok((vec![], vec!["unparsable command (unclosed quote) / コマンドの文が読めない(引用符が閉じていない)".to_string()])),
    };
    let mut cwd: String = if cwd0.is_empty() { ctx.work.clone() } else { cwd0.to_string() };
    let initial_cwd = cwd.clone();
    let mut vars: Vars = vars0.cloned().unwrap_or_default();
    let mut todo: std::collections::VecDeque<(Vec<Word>, Vec<Word>)> = segments(&toks).into_iter().collect();
    let mut scopes: Vec<(String, Vars)> = vec![];
    while let Some((words, reds)) = todo.pop_front() {
        if words.len() == 1 && (words[0].0 == "\x02(" || words[0].0 == "\x02)") {
            // サブシェル: 入る時の cd・変数を覚え、出る時に戻す
            if words[0].0 == "\x02(" {
                scopes.push((cwd.clone(), vars.clone()));
            } else if let Some((c0, v0)) = scopes.pop() {
                cwd = c0;
                vars = v0;
            }
            continue;
        }
        let cwd_before = cwd.clone();
        let mut sub: Vec<Sub> = vec![];
        let tg = match targets_of(&words, ctx, &mut vars, &mut cwd, Some(&mut sub)) {
            Ok(t) => t,
            Err(TErr::Unknown(u)) => {
                unknown.push(u);
                continue;
            }
            Err(TErr::Py(e)) => return Err(e),
        };
        remember_before_cd(&mut fb, &cwd_before, &cwd, &initial_cwd, ctx);
        for (op, raw) in tg {
            if raw.contains('\x01') {
                let bare = raw.replace('\x01', "").replace('\0', "$");
                if empty_var(&bare) && DESTRUCTIVE.contains(&op.as_str()) {
                    out.push(Vio { op, raw: bare.clone(), rp: format!("(variable may be empty / 空かもしれない: {})", bare), expired: false });
                } else if bare.starts_with('~') && tail1(&bare).chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') {
                    out.push(Vio { op, raw: bare.clone(), rp: format!("(another user's home / 他のユーザーのホーム: {})", bare), expired: false });
                } else {
                    unknown.push(bare);
                }
                continue;
            }
            if let Some((rp, expired)) = check_path(&raw, &cwd, ctx)? {
                out.push(Vio { op, raw, rp, expired });
            } else if !raw.starts_with('/') {
                for b in &fb {
                    if b != &cwd {
                        if let Some((rp, expired)) = check_path(&raw, b, ctx)? {
                            out.push(Vio { op, raw, rp, expired });
                            break;
                        }
                    }
                }
            }
        }
        for sb in sub {
            match sb {
                Sub::Sh(payload) => {
                    if depth >= 4 {
                        continue; // 文字列として読み直す入れ子は4段まで。find -exec・xargs(Words)は段数に数えず、この深さでも見る
                    }
                    let (o2, u2) = bash_violations_fb(&payload, &cwd, ctx, Some(&vars), depth + 1, &fb)?;
                    out.extend(o2);
                    unknown.extend(u2);
                }
                Sub::Words(w) => todo.push_front((w, vec![])),
            }
        }
        for (v, tl) in &reds {
            let raw = match expand(v, *tl, ctx, &vars) {
                Ok(r) => r,
                Err(_) => {
                    unknown.push(v.clone());
                    continue;
                }
            };
            if let Some((rp, expired)) = check_path(&raw, &cwd_before, ctx)? {
                out.push(Vio { op: ">".into(), raw, rp, expired });
            } else if !raw.starts_with('/') {
                for b in &fb {
                    if b != &cwd_before {
                        if let Some((rp, expired)) = check_path(&raw, b, ctx)? {
                            out.push(Vio { op: ">".into(), raw, rp, expired });
                            break;
                        }
                    }
                }
            }
        }
    }
    Ok((out, unknown))
}

fn attr_error(j: &Json) -> PyErr {
    PyErr::new("AttributeError", format!("'{}' object has no attribute 'get'", j.type_name()))
}

/// ti.get(key)(dict でなければ AttributeError)
fn ti_get<'a>(ti: &'a Json, key: &str) -> Result<Option<&'a Json>, PyErr> {
    if ti.is_dict() {
        Ok(ti.get(key))
    } else {
        Err(attr_error(ti))
    }
}

/// (止める行の一覧, 判定できなかった物)。1つでもあれば止める。
pub fn decide(payload: &Json, ctx: &Ctx) -> Result<(Vec<Vio>, Vec<String>), PyErr> {
    let tool: &str = match payload.get("tool_name") {
        Some(Json::Str(s)) => s.as_str(),
        _ => "", // 文字列でない物は、どの道具の名前にも当たらない
    };
    let empty = Json::Obj(vec![]);
    let ti: &Json = match payload.get("tool_input") {
        Some(j) if j.truthy() => j,
        _ => &empty,
    };
    let cwd: String = match payload.get("cwd") {
        Some(j) if j.truthy() => j.py_str(),
        _ => ctx.work.clone(),
    };
    if matches!(tool, "Write" | "Edit" | "MultiEdit" | "NotebookEdit") {
        let a = ti_get(ti, "file_path")?;
        let p: Option<&Json> = match a {
            Some(j) if j.truthy() => Some(j),
            _ => ti_get(ti, "notebook_path")?,
        };
        let p = match p {
            Some(j) if j.truthy() => j.py_str(),
            _ => return Ok((vec![], vec!["no file path / 書き先が無い".to_string()])), // 判定できない入力として記録に残す(通す)
        };
        let p = if p.starts_with('~') { format!("{}{}", ctx.home, tail1(&p)) } else { p };
        return Ok(match check_path(&p, &cwd, ctx)? {
            Some((rp, expired)) => (vec![Vio { op: tool.to_string(), raw: p, rp, expired }], vec![]),
            None => (vec![], vec![]),
        });
    }
    if tool == "Bash" {
        let c = match ti_get(ti, "command")? {
            Some(j) if j.truthy() => j.py_str(),
            _ => String::new(),
        };
        return bash_violations(&c, &cwd, ctx, None, 0);
    }
    Ok((vec![], vec![]))
}

pub fn message(v: &Vio) -> String {
    let head = format!(
        "Blocked / 止めました: outside the project / プロジェクトの外を触ろうとしています ({}: {})\n\
         Rule: the AI may not create or change files outside this project; each outside path needs the owner's explicit permission. / \
         決まり: AI はこのプロジェクトの外にファイルやフォルダを作らない・変えない。外は1件ごとに持ち主の許可が要ります。\n",
        v.op, v.rp
    );
    let tail = if v.expired {
        "A permit for this path exists but has expired. Ask the owner to renew it. / 許可の一覧にこの道がありますが期限が切れています(expired)。持ち主に改めて許可を取り、期限を更新してもらってください。"
    } else {
        "To allow it: ask the owner, then have them add path / approval / date to .claude/outside_guard_permit.json (the allow list cannot be overridden by environment variables). Or keep the work inside the project or /tmp. / \
         通すには: 持ち主に許可を取り、.claude/outside_guard_permit.json に path・approval・date を書いてもらってください(許可の一覧は環境変数で上書きできません)。プロジェクトの中か /tmp で済む形にできるなら、そちらへ。"
    };
    format!("{}{}", head, tail)
}
