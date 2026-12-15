//! 1つの文(単語の列)から「操作の先の道」を取り出す(Python 版の targets_of)。
//! 目次: 定数 / 前に付ける物の読み飛ばし / sub(入れ子) / git / tar・docker・zip・sort・unzip・cd / cp・mv・rsync など / find・curl・wget
use crate::ctx::Ctx;
use crate::expand::{expand, norm_t, operands, tilde_t, TErr, Vars};
use crate::gitlist::{git_readonly, tar_info};
use crate::lex::Word;
use crate::pypath::{basename, dirname, isdir, join, normpath};
use crate::pystr::{assign_full, assign_prefix, dollar_end, is_decimal, slice_from, slice_to};

pub type Target = (String, String);

/// 中身が見える入れ子(bash -c '…'・eval・find -exec …・xargs …)
#[derive(Debug, Clone)]
pub enum Sub {
    Sh(String),
    Words(Vec<Word>),
}

const SKIP_PREFIX: &[&str] = &[
    "then", "do", "else", "elif", "if", "while", "until", "!", "{", "}", "time", "command", "builtin", "nohup", "exec", "sudo", "env", "export", "local", "declare", "typeset", "readonly", "nice",
    "timeout", "ionice", "stdbuf", "setsid", "caffeinate",
];
fn prefix_arg(pre: &str) -> Option<&'static [&'static str]> {
    Some(match pre {
        "sudo" => &["-u", "-g", "-h", "-p", "-C", "-r", "-t", "-D", "-R", "-T", "-U"],
        "nice" => &["-n"],
        "ionice" => &["-c", "-n", "-p"],
        "env" => &["-u", "-C", "-S"],
        "timeout" => &["-s", "-k", "--signal", "--kill-after"],
        "stdbuf" => &["-i", "-o", "-e"],
        "caffeinate" => &["-t", "-w"],
        "time" => &[],
        _ => return None,
    })
}
const READONLY_CMDS: &[&str] = &[
    "ls", "cat", "grep", "egrep", "fgrep", "stat", "head", "tail", "wc", "file", "du", "df", "echo", "printf", "test", "[", "basename", "dirname", "diff", "cmp", "md5", "md5sum", "shasum", "sha256sum",
    "readlink", "realpath", "pwd", "true", "false",
];
const SHELLS: &[&str] = &["bash", "sh", "zsh", "dash", "ksh"];
const XARGS_ARG: &[&str] = &["-I", "-n", "-P", "-L", "-s", "-E", "-d", "-a", "--max-args", "--max-procs", "--max-lines", "--delimiter", "--arg-file", "--replace"];
const FIND_VAL: &[&str] = &[
    "-name", "-iname", "-path", "-ipath", "-wholename", "-iwholename", "-regex", "-iregex", "-lname", "-ilname", "-newer", "-samefile", "-user", "-group", "-perm", "-type", "-size", "-mtime", "-mmin",
];

fn s(x: &str) -> String {
    x.to_string()
}
fn t(op: &str, x: &str) -> Target {
    (op.to_string(), x.to_string())
}
/// `^-\d+$`
fn is_dash_digits(a: &str) -> bool {
    let a = dollar_end(a);
    match a.strip_prefix('-') {
        Some(r) => !r.is_empty() && r.chars().all(is_decimal),
        None => false,
    }
}
/// `^[\d.]+[smhd]?$`
fn is_duration(a: &str) -> bool {
    let a = dollar_end(a);
    let mut body = a;
    if let Some(c) = a.chars().last() {
        if "smhd".contains(c) {
            body = &a[..a.len() - c.len_utf8()];
        }
    }
    // 末尾の s・m・h・d は任意。「5s」は数字の後ろ、「s」だけは不可
    let ok_body = |b: &str| !b.is_empty() && b.chars().all(|c| is_decimal(c) || c == '.');
    ok_body(a) || ok_body(body)
}
/// `^-[A-Za-z]*c[A-Za-z]*$`
fn is_shell_c_opt(a: &str) -> bool {
    let a = dollar_end(a);
    match a.strip_prefix('-') {
        Some(r) => r.chars().all(|c| c.is_ascii_alphabetic()) && r.contains('c'),
        None => false,
    }
}
fn dash_x(x: &str) -> String {
    if x == "-" {
        "./-".to_string()
    } else {
        x.to_string()
    }
}
fn unq(w: &str) -> String {
    w.replace('\x01', "").replace('\0', "$")
}
fn after_eq(a: &str) -> String {
    a.split_once('=').map(|x| x.1).unwrap_or("").to_string()
}

pub fn targets_of(words: &[Word], ctx: &Ctx, vars: &mut Vars, cwd: &mut String, sub: Option<&mut Vec<Sub>>) -> Result<Vec<Target>, TErr> {
    let mut ws: Vec<String> = vec![];
    let mut lead = true;
    for (v, tl) in words {
        match expand(v, *tl, ctx, vars) {
            Ok(x) => ws.push(x),
            Err(_) => {
                ws.push(format!("\x01{}", v));
                if lead {
                    if let Some((name, _)) = assign_prefix(v) {
                        vars.remove(name); // 展開できない値を入れ直した変数は、古い値を捨てる
                    }
                }
            }
        }
        if !(SKIP_PREFIX.contains(&v.as_str()) || assign_prefix(v).is_some()) {
            lead = false;
        }
    }
    let mut off = 0usize;
    macro_rules! drop0 {
        () => {{
            ws.remove(0);
            off += 1;
        }};
    }
    while !ws.is_empty() && !ws[0].contains('\x01') && (SKIP_PREFIX.contains(&ws[0].as_str()) || assign_prefix(&ws[0]).is_some()) {
        let pre = ws[0].clone();
        if let Some((name, val)) = assign_full(&pre) {
            let val = if val == "~" || val.starts_with("~/") { format!("{}{}", ctx.home, slice_from(val, 1)) } else { val.to_string() };
            vars.insert(name.to_string(), val);
        }
        drop0!();
        if let Some(pa) = prefix_arg(&pre) {
            while !ws.is_empty() && ws[0].starts_with('-') && !ws[0].contains('\x01') {
                let a = ws[0].clone();
                drop0!();
                if pa.contains(&a.as_str()) && !ws.is_empty() {
                    drop0!();
                } else if pre == "nice" && is_dash_digits(&a) {
                }
            }
            if pre == "timeout" && !ws.is_empty() && is_duration(&ws[0]) {
                drop0!();
            }
        }
    }
    if ws.is_empty() || ws[0].contains('\x01') {
        return Ok(vec![]);
    }
    let cmd = basename(&ws[0]).to_string();
    let mut args: Vec<String> = ws[1..].to_vec();
    let mut out: Vec<Target> = vec![];
    if let Some(sub) = sub {
        for w in &ws {
            // 二重引用符の中の $(…) も、中身を同じ物差しで見る
            let c: Vec<char> = w.chars().collect();
            let starts: Vec<usize> = (0..c.len().saturating_sub(1)).filter(|&j| c[j] == '$' && c[j + 1] == '(').collect();
            for j in starts {
                let mut depth = 0i32;
                for k in j + 1..c.len() {
                    if c[k] == '(' {
                        depth += 1;
                    } else if c[k] == ')' {
                        depth -= 1;
                        if depth == 0 {
                            let inner: String = c[j + 2..k].iter().collect();
                            sub.push(Sub::Sh(unq(&inner)));
                            break;
                        }
                    }
                }
            }
        }
        if SHELLS.contains(&cmd.as_str()) {
            if args.len() >= 2 {
                for i in 0..args.len() - 1 {
                    if is_shell_c_opt(&args[i]) {
                        sub.push(Sub::Sh(unq(&args[i + 1])));
                        break;
                    }
                }
            }
        } else if cmd == "eval" && !args.is_empty() {
            sub.push(Sub::Sh(unq(&args.join(" "))));
        } else if cmd == "find" {
            let mut j = 0;
            while j < ws.len() {
                if matches!(ws[j].as_str(), "-exec" | "-execdir" | "-ok" | "-okdir") {
                    let k = (j + 1..ws.len()).find(|&x| ws[x] == ";" || ws[x] == "+").unwrap_or(ws.len());
                    if k > j + 1 {
                        sub.push(Sub::Words(words[off + j + 1..off + k].to_vec()));
                    }
                    j = k;
                }
                j += 1;
            }
        } else if cmd == "xargs" {
            let mut i = 0;
            while i < args.len() && args[i].starts_with('-') && args[i] != "--" {
                i += if XARGS_ARG.contains(&args[i].as_str()) { 2 } else { 1 };
            }
            if i < args.len() && args[i] == "--" {
                i += 1;
            }
            if i < args.len() {
                sub.push(Sub::Words(words[off + 1 + i..].to_vec()));
            }
        }
    }
    match cmd.as_str() {
        "git" => return git_targets(&args, ctx),
        "tar" => {
            let (modes, archive, ds) = tar_info(&args);
            if modes.contains(&'x') && !modes.contains(&'O') {
                let mut cum: Option<String> = None; // -C は前の -C からの相対で順に解く(GNU tar と同じ1通り)
                for d in &ds {
                    let c = match &cum {
                        Some(c) if !(d.starts_with('/') || d.starts_with('~')) => format!("{}/{}", c.trim_end_matches('/'), d),
                        _ => d.clone(),
                    };
                    out.push(t("tar x", &c));
                    cum = Some(c);
                }
                if ds.is_empty() {
                    out.push(t("tar x", "."));
                }
            }
            if let Some(a) = archive {
                if modes.iter().any(|c| "cru".contains(*c)) && a != "-" {
                    out.push(t("tar c", &a));
                }
            }
            return Ok(out);
        }
        "docker" | "podman" => {
            let k: Vec<&String> = args.iter().filter(|x| !x.starts_with('-')).collect();
            if k.first().map(|x| x.as_str()) == Some("cp") || (k.len() >= 2 && k[0] == "container" && k[1] == "cp") {
                let p = args.iter().position(|x| x == "cp").unwrap();
                let (o, _) = operands(&args[p + 1..], &[]);
                let isct = |x: &str| x.contains(':') && !x.split_once(':').unwrap().0.contains('/') && !x.starts_with('.');
                if o.len() == 2 && isct(&o[0]) && !isct(&o[1]) {
                    return Ok(if o[1] != "-" { vec![t("docker cp", &o[1])] } else { vec![] });
                }
            }
            return Ok(vec![]);
        }
        "zip" => {
            let (o, v) = operands(&args, &["-x", "-i", "-b", "-t", "-tt", "-P", "-n", "-O", "-fz", "-ll", "--output-file"]);
            let dest: Option<String> = if args.iter().any(|a| a == "-O" || a == "--output-file") {
                match v.last() {
                    Some(x) => Some(x.clone()),
                    None => return Err(TErr::Py(crate::pypath::PyErr::new("IndexError", "list index out of range"))),
                }
            } else {
                o.first().cloned()
            };
            return Ok(match dest {
                Some(d) if !d.is_empty() && d != "-" => vec![t("zip", &d)],
                _ => vec![],
            });
        }
        "sort" => {
            let mut o: Vec<Target> = args.iter().filter(|a| a.starts_with("-o") && a.chars().count() > 2 && !a.starts_with("--")).map(|a| t("sort -o", slice_from(a, 2))).collect();
            if args.len() >= 2 {
                for i in 0..args.len() - 1 {
                    if args[i] == "-o" {
                        o.push(t("sort -o", &args[i + 1]));
                    }
                }
            }
            for a in &args {
                if let Some(v) = a.strip_prefix("--output=") {
                    o.push(t("sort -o", v));
                }
            }
            return Ok(o);
        }
        "unset" => {
            for a in &args {
                vars.insert(a.clone(), String::new()); // 空になった変数として扱う
            }
            return Ok(vec![]);
        }
        "unzip" => {
            let reads = args.iter().any(|a| {
                let b = dollar_end(a);
                match b.strip_prefix('-') {
                    Some(r) => !r.is_empty() && r.chars().all(|c| c.is_ascii_alphabetic()) && r.chars().any(|c| "lvtpzZ".contains(c)),
                    None => false,
                }
            });
            if reads {
                return Ok(vec![]);
            }
            let mut d: Option<&String> = None;
            if args.len() >= 2 {
                for i in 0..args.len() - 1 {
                    if args[i] == "-d" {
                        d = Some(&args[i + 1]);
                        break;
                    }
                }
            }
            return Ok(vec![(s("unzip"), match d {
                Some(x) if !x.is_empty() => x.clone(),
                _ => s("."),
            })]);
        }
        "cd" | "pushd" => {
            let (o, _) = operands(&args, &[]);
            if let Some(f) = o.first() {
                if f.contains('\x01') {
                    return Err(TErr::Unknown(f.replace('\x01', "")));
                }
            }
            if o.is_empty() {
                *cwd = ctx.home.clone();
            } else if o[0] != "-" {
                *cwd = normpath(&if o[0].starts_with('/') { o[0].clone() } else { format!("{}/{}", cwd, o[0]) });
            }
            return Ok(vec![]);
        }
        _ => {}
    }
    match cmd.as_str() {
        "mkdir" => {
            let (o, _) = operands(&args, &["-m", "--mode"]);
            out = o.iter().map(|x| t("mkdir", x)).collect();
        }
        "touch" => {
            let (o, _) = operands(&args, &["-t", "-d", "-r", "-A", "--date", "--reference"]);
            out = o.iter().map(|x| t("touch", x)).collect();
        }
        "rm" | "rmdir" | "unlink" => {
            let (o, _) = operands(&args, &[]);
            out = o.iter().map(|x| t(&cmd, x)).collect();
        }
        "tee" => {
            let (o, _) = operands(&args, &[]);
            out = o.iter().map(|x| t("tee", x)).collect();
        }
        "mv" => {
            let (a2, tg) = norm_t(&args, &cmd);
            let tg = tilde_t(&tg, ctx);
            let (o, _) = operands(&a2, &["-t", "-S", "--suffix", "--target-directory"]);
            out = o.iter().chain(tg.iter()).map(|x| t("mv", &dash_x(x))).collect();
        }
        "cp" | "install" | "ditto" | "rsync" | "ln" => {
            out = copy_like(&cmd, &mut args, ctx, cwd);
        }
        "dd" => out = args.iter().filter(|a| a.starts_with("of=")).map(|a| t("dd", slice_from(a, 3))).collect(),
        "sed" => {
            let (ins, has_script, o) = sed_info(&args);
            if ins {
                let list: &[String] = if has_script { &o } else { o.get(1..).unwrap_or(&[]) };
                out = list.iter().map(|x| t("sed -i", x)).collect();
            }
        }
        "find" => find_targets(&args, &mut out, cwd),
        "curl" => {
            let mut a2: Vec<String> = vec![];
            for a in &args {
                if a.starts_with("-o") && a.chars().count() > 2 {
                    a2.push(slice_to(a, 2).to_string());
                    a2.push(slice_from(a, 2).to_string());
                } else {
                    a2.push(a.clone());
                }
            }
            args = a2;
            let (_, v) = operands(&args, &["-o", "--output", "--output-dir"]);
            out = v.iter().map(|x| t("curl -o", x)).collect();
            if args.iter().any(|a| a == "-O" || a == "--remote-name") && out.is_empty() {
                out = vec![t("curl -O", ".")];
            }
        }
        "wget" => {
            let mut a2: Vec<String> = vec![];
            for a in &args {
                let h = slice_to(a, 2);
                if (h == "-O" || h == "-P") && a.chars().count() > 2 && !a.starts_with("--") {
                    a2.push(h.to_string());
                    a2.push(slice_from(a, 2).to_string());
                } else {
                    a2.push(a.clone());
                }
            }
            args = a2;
            let (_, v) = operands(&args, &["-O", "-P", "--output-document", "--directory-prefix"]);
            out = v.iter().map(|x| t("wget -O", x)).collect();
            if out.is_empty() {
                out = vec![t("wget", ".")];
            }
        }
        _ => {}
    }
    Ok(out.into_iter().filter(|(_, x)| x != "-").collect())
}

/// `^[^/]*:`(host:道 の形)
fn is_host_colon(x: &str) -> bool {
    x.split('/').next().unwrap_or("").contains(':')
}
/// `^-[A-Za-z]*n[A-Za-z]*$`
fn is_short_n_group(a: &str) -> bool {
    let a = dollar_end(a);
    match a.strip_prefix('-') {
        Some(r) => r.chars().all(|c| c.is_ascii_alphabetic()) && r.contains('n'),
        None => false,
    }
}

/// sed の引数を読む: (その場で書き換える -i があるか, 式が -e・-f で渡されたか, オプションを除いた引数)。
/// 短いオプションの束(-Ei・-ni・-i.bak・-es/a/b/)と、--in-place の略(--in など)・--expression=式 も読む。
fn sed_info(args: &[String]) -> (bool, bool, Vec<String>) {
    let (mut ins, mut has_script) = (false, false);
    let mut ops: Vec<String> = vec![];
    let mut dd = false;
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        i += 1;
        if dd || a.is_empty() || !a.starts_with('-') || a == "-" {
            ops.push(a.to_string());
            continue;
        }
        if a == "--" {
            dd = true;
            continue;
        }
        if let Some(long) = a.strip_prefix("--") {
            let (name, has_eq) = match long.split_once('=') {
                Some((n, _)) => (n, true),
                None => (long, false),
            };
            let is = |full: &str| name.len() >= 2 && full.starts_with(name);
            if is("in-place") {
                ins = true;
            } else if is("expression") || is("file") {
                has_script = true;
                if !has_eq {
                    i += 1;
                }
            } else if is("line-length") && !has_eq && args.get(i).is_some_and(|n| !n.starts_with('-')) {
                i += 1;
            }
            continue;
        }
        let ch: Vec<char> = a.chars().skip(1).collect();
        for (k, c) in ch.iter().enumerate() {
            match c {
                'i' | 'I' => {
                    ins = true; // -I は macOS の sed の書き換え(複数ファイル用)
                    // macOS の sed は -i の接尾辞が必須で、`-i ''`(空の接尾辞)が普通の書き方。空の引数を式と取り違えない。
                    // GNU の sed では `-i ''` の '' は式なので、macOS の時だけ食べる(接尾辞が空でない物は、式との区別がつかないので今までどおり)
                    if cfg!(target_os = "macos") && k + 1 == ch.len() && args.get(i).is_some_and(|n| n.is_empty()) {
                        i += 1;
                    }
                    break; // 後ろは接尾辞
                }
                'e' | 'f' => {
                    has_script = true;
                    if k + 1 == ch.len() {
                        i += 1;
                    }
                    break;
                }
                'l' => {
                    // GNU の -l N は値を取る。macOS の -l は値を取らない(行ごとに出すだけ)ので、macOS では次を食べない。
                    // GNU でも、次が - で始まる引数なら値とは読まない(-i を飲み込んで上書きを見落とさないため)
                    let next_is_value = !cfg!(target_os = "macos") && k + 1 == ch.len() && args.get(i).is_some_and(|n| !n.starts_with('-'));
                    if next_is_value {
                        i += 1;
                    }
                    // GNU の -lN は後ろが数字なら値。数字でない文字が続く形(`-li` など)は GNU でも値の誤りで動かないが、
                    // 止める側に倒して後ろを旗として読み続ける(-i を見落とさない)
                    if !cfg!(target_os = "macos") && ch[k + 1..].iter().all(|d| d.is_ascii_digit()) {
                        break;
                    }
                }
                _ => {}
            }
        }
    }
    (ins, has_script, ops)
}

/// -files0-from の一覧(NUL 区切り)を読む。普通のファイルで読めた時だけ Some(空でない項目)
fn read_files0(f: &str, cwd: &str) -> Option<Vec<String>> {
    use crate::pypath::{os_to_string, pth};
    use std::io::Read;
    if f.contains('\x01') || f.contains('\0') {
        return None;
    }
    let path = if f.starts_with('/') { f.to_string() } else { format!("{}/{}", cwd, f) };
    let p = pth(&path);
    if !std::fs::metadata(&p).ok()?.is_file() {
        return None;
    }
    let mut buf = Vec::new();
    std::fs::File::open(&p).ok()?.take(1 << 20).read_to_end(&mut buf).ok()?;
    #[cfg(unix)]
    let conv = |e: &[u8]| os_to_string(std::os::unix::ffi::OsStrExt::from_bytes(e));
    #[cfg(not(unix))]
    let conv = |e: &[u8]| String::from_utf8_lossy(e).to_string();
    Some(buf.split(|b| *b == 0).filter(|e| !e.is_empty()).map(conv).collect())
}

fn find_targets(args: &[String], out: &mut Vec<Target>, cwd: &str) {
    let mut has_del = false;
    let mut j = 0;
    while j < args.len() {
        let a = args[j].as_str();
        if FIND_VAL.contains(&a) {
            j += 2;
            continue;
        }
        if matches!(a, "-fprint" | "-fprint0" | "-fls") && j + 1 < args.len() {
            out.push((format!("find {}", a), args[j + 1].clone()));
            j += 2;
            continue;
        }
        if a == "-fprintf" && j + 1 < args.len() {
            out.push((format!("find {}", a), args[j + 1].clone()));
            j += 3;
            continue;
        }
        if a == "-delete" {
            has_del = true;
        }
        j += 1;
    }
    let mut inner: Vec<String> = vec![];
    for (j, a) in args.iter().enumerate() {
        if matches!(a.as_str(), "-exec" | "-execdir" | "-ok" | "-okdir") && j + 1 < args.len() {
            inner.push(basename(&args[j + 1]).to_string());
        }
    }
    let read_only = !inner.is_empty() && !has_del && inner.iter().all(|c| READONLY_CMDS.contains(&c.as_str()));
    if !read_only && (has_del || !inner.is_empty()) {
        // 先頭のオプション(-H -L -P -D 値 -O数字)を飛ばしてから、起点を探す
        let mut i = 0;
        while i < args.len() {
            let a = args[i].as_str();
            if a == "-H" || a == "-L" || a == "-P" || (a.starts_with("-O") && a.len() > 2 && a[2..].chars().all(|c| c.is_ascii_alphanumeric())) {
                i += 1;
            } else if a == "-D" {
                i += 2;
            } else if a.starts_with("-D") && a.len() > 2 {
                i += 1;
            } else {
                break;
            }
        }
        let mut starts = 0;
        for a in args.iter().skip(i) {
            if a.starts_with('-') || a.starts_with('(') || a.starts_with('!') {
                break;
            }
            out.push(t("find -delete/-exec", a));
            starts += 1;
        }
        if starts == 0 {
            out.push(t("find -delete/-exec", ".")); // 起点を省くと GNU find は今の場所から始める
        }
        // GNU find の -files0-from FILE: 起点は FILE の中(NUL 区切り)にある。読める普通のファイルなら中身の起点を全部見る。
        // 読めない・標準入力(-)なら起点が分からないので、止める側に倒す(Windows 形と同じ「判定できない」の扱い)
        if let Some(k) = args.iter().position(|a| a == "-files0-from") {
            match args.get(k + 1) {
                Some(f) if f != "-" => match read_files0(f, cwd) {
                    Some(list) => {
                        for e in list {
                            out.push(t("find -delete/-exec", &e));
                        }
                    }
                    None => out.push(t("find -delete/-exec", &format!("\\\\files0-from: list cannot be read: {}", f))),
                },
                _ => out.push(t("find -delete/-exec", "\\\\files0-from: list is not a readable file")),
            }
        }
    }
}

fn git_targets(args: &[String], ctx: &Ctx) -> Result<Vec<Target>, TErr> {
    let mut base = String::new();
    let mut i = 0;
    let mut subcmd: Option<&str> = None;
    let mut gdirs: Vec<String> = vec![];
    while i < args.len() {
        let a = args[i].as_str();
        if a == "-C" && i + 1 < args.len() {
            let v = &args[i + 1];
            base = if v.starts_with('/') || base.is_empty() { v.clone() } else { format!("{}/{}", base, v) };
            i += 2;
            continue;
        }
        if (a == "--git-dir" || a == "--work-tree") && i + 1 < args.len() {
            gdirs.push(args[i + 1].clone());
            i += 2;
            continue;
        }
        if a.starts_with("--git-dir=") || a.starts_with("--work-tree=") {
            gdirs.push(after_eq(a));
            i += 1;
            continue;
        }
        if (a == "-c" || a == "--namespace") && i + 1 < args.len() {
            i += 2;
            continue;
        }
        if a.starts_with('-') {
            i += 1;
            continue;
        }
        subcmd = Some(a);
        break;
    }
    let rest: &[String] = if subcmd.is_some() { &args[i + 1..] } else { &[] };
    let jn = |d: &str| -> String {
        if !base.is_empty() && !d.starts_with('/') {
            format!("{}/{}", base, d)
        } else {
            d.to_string()
        }
    };
    let sep: Option<String> = {
        let a = (0..rest.len().saturating_sub(1)).find(|&k| rest[k] == "--separate-git-dir").map(|k| rest[k + 1].clone()).filter(|x| !x.is_empty());
        a.or_else(|| rest.iter().find(|a| a.starts_with("--separate-git-dir=")).map(|a| after_eq(a)).filter(|x| !x.is_empty()))
    };
    let ro = match subcmd {
        None => true,
        Some(sc) => git_readonly(sc, rest),
    };
    let mut extra: Vec<Target> = if !ro { gdirs.iter().map(|x| t("git --git-dir/--work-tree", &jn(x))).collect() } else { vec![] };
    if let Some(sp) = &sep {
        extra.push(t("git --separate-git-dir", &jn(sp)));
    }
    let mut out: Vec<Target> = vec![];
    let sc = subcmd.unwrap_or("");
    if subcmd == Some("clone") {
        let (o, _) = operands(rest, &["-b", "--branch", "--depth", "-o", "--origin", "-c", "--config", "--reference", "--separate-git-dir", "-j", "--jobs", "--template", "-u", "--upload-pack", "--filter"]);
        let dest = if o.len() > 1 {
            o[1].clone()
        } else if let Some(o0) = o.first() {
            let a = o0.trim_end_matches('/');
            let a = a.strip_suffix(".git").unwrap_or(a);
            let a = a.rsplit('/').next().unwrap();
            a.rsplit(':').next().unwrap().to_string()
        } else {
            ".".to_string()
        };
        out = vec![t("git clone", &jn(&dest))];
        out.extend(extra);
    } else if subcmd == Some("init") {
        let (o, _) = operands(rest, &["--template", "-b", "--initial-branch", "--separate-git-dir"]);
        let d = o.first().cloned().unwrap_or_else(|| ".".to_string());
        out = vec![t("git init", &jn(&d))];
        out.extend(extra);
    } else if subcmd == Some("worktree") && rest.first().map(|x| x.as_str()) == Some("add") {
        let (o, _) = operands(&rest[1..], &["-b", "-B", "--reason"]);
        if let Some(o0) = o.first() {
            out.push(t("git worktree add", &jn(o0)));
        }
        out.extend(extra);
        if !base.is_empty() {
            out.push(t("git -C worktree", &base));
        }
    } else if !ro {
        out = extra;
        let op = if !base.is_empty() { format!("git -C {}", sc) } else { format!("git {}", sc) };
        out.push((op, if base.is_empty() { ".".to_string() } else { base.clone() }));
        if sc == "config" {
            let fl = (0..rest.len().saturating_sub(1)).find(|&k| rest[k] == "-f" || rest[k] == "--file").map(|k| rest[k + 1].clone()).filter(|x| !x.is_empty()).or_else(|| {
                rest.iter().find(|a| a.starts_with("--file=")).map(|a| after_eq(a)).filter(|x| !x.is_empty())
            });
            if rest.iter().any(|a| a == "--global") {
                out.push(t("git config --global", &format!("{}/.gitconfig", ctx.home)));
            }
            if rest.iter().any(|a| a == "--system") {
                out.push(t("git config --system", "/etc/gitconfig"));
            }
            if let Some(f) = fl {
                out.push(t("git config --file", &jn(&f)));
            }
        }
    }
    // 出力をファイルへ書くオプション。読むだけの判定と別に、その先を見る
    let dash_o = sc == "archive" || sc == "format-patch";
    for (k, a) in rest.iter().enumerate() {
        if a == "--" {
            break;
        }
        let is_opt = a == "--output" || a == "--output-directory" || (dash_o && a == "-o");
        if is_opt && k + 1 < rest.len() {
            out.push((format!("git {} {}", sc, a), jn(&rest[k + 1])));
        } else if a.starts_with("--output=") || a.starts_with("--output-directory=") {
            let (name, val) = a.split_once('=').unwrap();
            let v = tilde_t(&[val.to_string()], ctx).remove(0);
            out.push((format!("git {} {}", sc, name), jn(&v)));
        } else if dash_o && a.starts_with("-o") && a.chars().count() > 2 && !a.starts_with("--") {
            out.push((format!("git {} -o", sc), jn(slice_from(a, 2))));
        }
    }
    if subcmd == Some("bundle") && rest.first().map(|x| x.as_str()) == Some("create") {
        let (o, _) = operands(&rest[1..], &["--version"]);
        if let Some(o0) = o.first() {
            out.push(t("git bundle create", &jn(o0)));
        }
    }
    Ok(out.into_iter().filter(|(_, x)| x != "-").collect())
}

/// cp・install・ditto・rsync・ln(Python 版の長い分岐)
fn copy_like(cmd: &str, args: &mut Vec<String>, ctx: &Ctx, cwd: &str) -> Vec<Target> {
    let wa: &[&str] = match cmd {
        "cp" => &["-t", "--target-directory", "-S", "--suffix"],
        "install" => &["-m", "-o", "-g", "-t", "-S", "-B", "--suffix", "--mode", "--owner", "--group"],
        "ditto" => &["--arch", "--bom"],
        "ln" => &["-t", "--target-directory", "-S", "--suffix"],
        _ => &["-e", "--rsh", "--exclude", "--include", "--exclude-from", "--include-from", "-f", "--filter", "--files-from", "--backup-dir", "--log-file", "--partial-dir", "--temp-dir", "-T", "--compare-dest"],
    };
    let mut extra_r: Vec<Target> = vec![];
    if cmd == "rsync" {
        let dry = args.iter().any(|a| a == "--dry-run" || is_short_n_group(a)); // 試しに流すだけ(でも --log-file は書く)
        let mut lg: Vec<String> = (0..args.len().saturating_sub(1)).filter(|&k| args[k] == "--log-file").map(|k| args[k + 1].clone()).collect();
        lg.extend(args.iter().filter(|a| a.starts_with("--log-file=")).map(|a| after_eq(a)));
        extra_r = lg.iter().map(|x| t("rsync --log-file", x)).collect();
        if args.iter().any(|a| a == "--remove-source-files") && !dry {
            let (oo, _) = operands(args, wa);
            let n = oo.len().saturating_sub(1);
            for x in &oo[..n] {
                if !is_host_colon(x) {
                    extra_r.push(t("rsync --remove-source-files", x));
                }
            }
        }
        if dry {
            return extra_r;
        }
        let (oo, _) = operands(args, wa);
        let dest: Option<String> = if oo.len() >= 2 && !is_host_colon(&oo[oo.len() - 1]) { Some(oo[oo.len() - 1].clone()) } else { None }.filter(|d| !d.is_empty());
        for k in 0..args.len() {
            let a = args[k].clone();
            for opt in ["--backup-dir", "--partial-dir", "--temp-dir", "-T"] {
                let vals: Vec<String> = if a == opt && k + 1 < args.len() {
                    vec![args[k + 1].clone()]
                } else if opt.starts_with("--") && a.starts_with(&format!("{}=", opt)) {
                    tilde_t(&[after_eq(&a)], ctx)
                } else if opt == "-T" && a.starts_with("-T") && a.chars().count() > 2 {
                    tilde_t(&[slice_from(&a, 2).to_string()], ctx)
                } else {
                    vec![]
                };
                for x in vals {
                    if !(x.starts_with('/') || x.starts_with('~') || x.starts_with('$')) && !x.contains('\x01') {
                        let mut bases: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
                        if opt == "--temp-dir" || opt == "-T" || dest.is_none() {
                            bases.insert(".".to_string());
                        }
                        if let Some(d) = &dest {
                            let dd = { let r = d.trim_end_matches('/'); if r.is_empty() { "/".to_string() } else { r.to_string() } };
                            let isd = d.ends_with('/') || isdir(&if dd.starts_with('/') { dd.clone() } else { join(cwd, &dd) });
                            bases.insert(dd.clone());
                            if !isd {
                                let dn = dirname(&dd);
                                bases.insert(if dn.is_empty() { ".".to_string() } else { dn });
                            }
                        }
                        for b in bases {
                            extra_r.push((format!("rsync {}", opt), format!("{}/{}", b, x)));
                        }
                    } else {
                        extra_r.push((format!("rsync {}", opt), x));
                    }
                }
            }
        }
    }
    let mut t_opt = false;
    let mut tg: Vec<String> = vec![];
    let mut inst_d = false;
    if cmd == "install" {
        for k in 0..args.len() {
            let a = args[k].as_str();
            if a == "--" {
                break;
            }
            if a.starts_with("--") {
                if a.chars().count() >= 4 && "--directory".starts_with(a) {
                    inst_d = true;
                }
                continue;
            }
            if !a.starts_with('-') || a == "-" {
                continue;
            }
            for (idx, c) in a.chars().enumerate().skip(1) {
                if c == 'd' {
                    inst_d = true;
                }
                if c == 'M' {
                    let rest = slice_from(a, idx + 1);
                    let mv = if !rest.is_empty() { rest.to_string() } else { args.get(k + 1).cloned().unwrap_or_default() };
                    if !mv.is_empty() {
                        extra_r.push(t("install -M", &mv));
                    }
                    break;
                }
                if "mogSBfNTt".contains(c) {
                    break;
                }
            }
        }
    }
    if cmd == "cp" || cmd == "install" || cmd == "ln" {
        let (a2, g) = norm_t(args, cmd);
        *args = a2;
        tg = tilde_t(&g, ctx);
        t_opt = !tg.is_empty();
    }
    let (o, _) = operands(args, wa);
    let mut res: Vec<Target> = vec![];
    if inst_d {
        res = o.iter().map(|x| t(cmd, x)).collect();
    } else if t_opt {
        res = tg.iter().map(|x| t(cmd, x)).collect();
    } else if cmd == "ln" && o.len() == 1 {
        res.push(t("ln", "."));
    } else if cmd == "rsync" && o.len() == 1 {
    } else if let Some(last) = o.last() {
        res.push(t(cmd, last));
    }
    if cmd == "cp" || cmd == "install" || cmd == "ln" {
        res = res.into_iter().map(|(op, x)| (op, dash_x(&x))).collect();
    }
    if cmd == "cp" && !inst_d {
        // 行き先が今ある(同名の)フォルダなら、cp が実際に書く「フォルダ/元の名前」も見る(それが外を指すリンクなら外を上書きするので)
        let (dirs, srcs): (Vec<String>, &[String]) = if t_opt { (tg.clone(), &o[..]) } else { (o.last().cloned().into_iter().collect(), &o[..o.len().saturating_sub(1)]) };
        for d in dirs {
            if d.is_empty() || d.contains('\x01') || d.starts_with('~') {
                continue;
            }
            let full = if d.starts_with('/') { d.clone() } else { format!("{}/{}", cwd, d) };
            if !isdir(&full) {
                continue;
            }
            for sname in srcs {
                let b = basename(sname.trim_end_matches('/'));
                if b.is_empty() || b == "." || b == ".." || sname.contains('\x01') || b.contains(['*', '?', '[']) {
                    continue;
                }
                extra_r.push(t("cp", &join(&d, b)));
            }
        }
    }
    res.extend(extra_r);
    res
}
