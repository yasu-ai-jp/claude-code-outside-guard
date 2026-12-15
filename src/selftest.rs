//! `--selftest` と `cargo test` が共有する試験(Python 版 outside_guard_selftest.py の全項目)。
//! 仮のホーム・仮のプロジェクトを /tmp に作って走らせ、本物の外には何も作らない。
//! 目次: T(試験の道具: chk・call・bash・stops・passes・gap) / run_all(準備 → 3つの部分 → まとめ)
//! 試験の中身は selftest_a.rs(Write・Bash の止める形・許可の一覧・記録)・selftest_b.rs(子プロセス・git・tar・rsync など)・selftest_c.rs(残り)。表は selftest_data.rs。
use crate::ctx::{make_ctx, Ctx, CtxOpts, Dt};
use crate::pyjson::{loads, quote_ascii, Json};
use crate::run::run;
use std::path::{Path, PathBuf};

pub const EXPECTED_ITEMS: usize = 519;

pub enum Kind {
    Stops,
    Passes,
}

pub struct T {
    pub base: PathBuf,
    pub home: PathBuf,
    pub work: PathBuf,
    pub tmpok: PathBuf,
    pub ctx: Ctx,
    pub n: usize,
    pub ok: bool,
    pub failed: Vec<String>,
    pub gaps: Vec<(String, String, Option<bool>)>,
    pub quiet: bool,
}

pub struct Report {
    pub items: usize,
    pub failed: Vec<String>,
    pub gaps: usize,
    pub improved: usize,
}

/// Python の shlex.quote
pub fn shlex_quote(s: &str) -> String {
    if s.is_empty() {
        return "''".to_string();
    }
    if s.chars().all(|c| c.is_ascii_alphanumeric() || "@%+=:,./-_".contains(c)) {
        return s.to_string();
    }
    format!("'{}'", s.replace('\'', "'\"'\"'"))
}

pub fn first_line(s: &str) -> &str {
    s.split('\n').next().unwrap_or("")
}
pub fn cut(s: &str, n: usize) -> String {
    crate::pystr::head_chars(s, n)
}

fn mkdtemp() -> Result<PathBuf, String> {
    use std::hash::{BuildHasher, Hasher};
    let chars: Vec<char> = "abcdefghijklmnopqrstuvwxyz0123456789_".chars().collect();
    // Python の tempfile と同じく、空・相対・無い TMPDIR は飛ばして /tmp に戻す(相対だと起動した場所に試験データを作ってしまう)
    let mut tmp = PathBuf::from("/tmp");
    for k in ["TMPDIR", "TEMP", "TMP"] {
        if let Some(v) = std::env::var_os(k) {
            let c = PathBuf::from(v);
            if c.is_absolute() && c.is_dir() {
                tmp = c;
                break;
            }
        }
    }
    let mut last = String::new();
    for _ in 0..100 {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u32(std::process::id());
        let mut r = h.finish();
        let mut name = String::from("guard_selftest_");
        for _ in 0..8 {
            name.push(chars[(r % chars.len() as u64) as usize]);
            r /= chars.len() as u64;
            if r == 0 {
                r = std::collections::hash_map::RandomState::new().build_hasher().finish();
            }
        }
        let p = tmp.join(name);
        let mut b = std::fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            b.mode(0o700); // Python の tempfile.mkdtemp と同じ、作った人だけの権限
        }
        match b.create(&p) {
            Ok(()) => return Ok(p),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => last = e.to_string(), // 名前の衝突だけ、回数を決めてやり直す
            Err(e) => return Err(format!("cannot create a temporary folder in {}: {}", tmp.display(), e)),
        }
    }
    Err(format!("cannot create a temporary folder in {}: {}", tmp.display(), last))
}

impl T {
    pub fn w_(&self) -> String {
        self.work.to_string_lossy().to_string()
    }
    pub fn h_(&self) -> String {
        self.home.to_string_lossy().to_string()
    }
    pub fn tmpok_(&self) -> String {
        self.tmpok.to_string_lossy().to_string()
    }
    /// 表の中の {W_} {D} {tmpok} {H_} を、仮の場所へ置き換える
    pub fn fx(&self, s: &str) -> String {
        s.replace("{W_}", &self.w_()).replace("{D}", "~/Documents/x").replace("{tmpok}", &self.tmpok_()).replace("{H_}", &self.h_())
    }
    pub fn chk(&mut self, name: &str, c: bool) {
        self.ok &= c;
        self.n += 1;
        if !c {
            self.failed.push(name.to_string());
        }
        if !self.quiet {
            println!("{}{}", if c { "OK  " } else { "NG  " }, name);
        }
    }
    pub fn run_raw(&self, raw: &str) -> (i32, String) {
        run(raw, &self.ctx)
    }
    /// call(tool, cwd, **tool_input)
    pub fn call(&self, tool: &str, cwd: Option<&Path>, ti: &[(&str, &str)]) -> (i32, String) {
        let cwd_s = cwd.map(|c| c.to_string_lossy().to_string()).unwrap_or_else(|| self.w_());
        let tis: Vec<String> = ti.iter().map(|(k, v)| format!("{}: {}", quote_ascii(k), quote_ascii(v))).collect();
        let raw = format!("{{\"tool_name\": {}, \"tool_input\": {{{}}}, \"cwd\": {}, \"session_id\": \"s\"}}", quote_ascii(tool), tis.join(", "), quote_ascii(&cwd_s));
        run(&raw, &self.ctx)
    }
    pub fn bash(&self, cmd: &str, cwd: Option<&Path>) -> (i32, String) {
        self.call("Bash", cwd, &[("command", cmd)])
    }
    pub fn stops(&self, cmd: &str) -> bool {
        self.bash(cmd, None).0 == 2
    }
    pub fn passes(&self, cmd: &str) -> bool {
        self.bash(cmd, None).0 == 0
    }
    pub fn stops_at(&self, cmd: &str, cwd: &Path) -> bool {
        self.bash(cmd, Some(cwd)).0 == 2
    }
    pub fn passes_at(&self, cmd: &str, cwd: &Path) -> bool {
        self.bash(cmd, Some(cwd)).0 == 0
    }
    /// 表の1行ずつ `chk(f"{prefix}{c...}", stops(c))`(または passes)。cut_n は c[:n]、fl は splitlines()[0]
    pub fn each(&mut self, kind: Kind, prefix: &str, list: &[&str], cut_n: Option<usize>, fl: bool, cwd: Option<&Path>) {
        for raw in list {
            let c = self.fx(raw);
            let shown = if fl { first_line(&c).to_string() } else { c.clone() };
            let shown = match cut_n {
                Some(n) => cut(&shown, n),
                None => shown,
            };
            let r = self.bash(&c, cwd).0;
            let good = match kind {
                Kind::Stops => r == 2,
                Kind::Passes => r == 0,
            };
            self.chk(&format!("{}{}", prefix, shown), good);
        }
    }
    /// `chk(f"{name_prefix}{c}", stops/passes(cmd_prefix + c))`(名前の c は元のまま)
    pub fn each_p(&mut self, kind: Kind, name_prefix: &str, cmd_prefix: &str, list: &[&str], cwd: Option<&Path>) {
        for c in list {
            let r = self.bash(&format!("{}{}", cmd_prefix, c), cwd).0;
            let good = match kind {
                Kind::Stops => r == 2,
                Kind::Passes => r == 0,
            };
            self.chk(&format!("{}{}", name_prefix, c), good);
        }
    }
    pub fn gap(&mut self, name: &str, cmd: &str) {
        let passed = self.passes(cmd);
        self.gaps.push((name.to_string(), cmd.to_string(), Some(passed)));
        if !self.quiet {
            println!("{}{}  <- {}", if passed { "GAP " } else { "IMPROVED " }, name, cut(first_line(cmd), 60));
        }
    }
    pub fn note(&mut self, name: &str, why: &str) {
        self.gaps.push((name.to_string(), why.to_string(), None));
        if !self.quiet {
            println!("GAP(未検証) {}  <- {}", name, why);
        }
    }
    /// 記録(blocked.jsonl)の行を読む
    pub fn rows(&self) -> Vec<Json> {
        let text = std::fs::read_to_string(&self.ctx.log).unwrap_or_default();
        text.split('\n').filter(|l| !l.is_empty()).filter_map(|l| loads(l, 900).ok()).collect()
    }
    pub fn log_text(&self) -> String {
        std::fs::read_to_string(&self.ctx.log).unwrap_or_default()
    }
    pub fn permit(&self, entries: &[String]) {
        std::fs::write(&self.ctx.permit, format!("{{\"allow\": [{}]}}", entries.join(", "))).unwrap();
    }
}

/// 許可の一覧の1項目(辞書)を作る。base に over を重ねる(Python の {**ok_e, ...})
pub fn ent(base: &[(&str, String)], over: &[(&str, &str)]) -> String {
    let mut kv: Vec<(String, String)> = base.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
    for (k, v) in over {
        match kv.iter_mut().find(|(kk, _)| kk == k) {
            Some(s) => s.1 = v.to_string(),
            None => kv.push((k.to_string(), v.to_string())),
        }
    }
    format!("{{{}}}", kv.iter().map(|(k, v)| format!("{}: {}", crate::pyjson::quote(k), crate::pyjson::quote(v))).collect::<Vec<_>>().join(", "))
}

#[cfg(unix)]
fn symlink(a: &Path, b: &Path) {
    std::os::unix::fs::symlink(a, b).unwrap();
}

/// 試験を全部走らせる。quiet なら項目の行を印字しない
pub fn run_all(quiet: bool) -> Result<Report, String> {
    let base = std::fs::canonicalize(mkdtemp()?).map_err(|e| e.to_string())?;
    let home = base.join("home");
    let work = base.join("work");
    let tmpok = base.join("tmpok");
    for d in [home.join("Documents"), home.join("Desktop"), home.join(".claude"), work.join(".claude"), tmpok.clone()] {
        std::fs::create_dir_all(d).unwrap();
    }
    symlink(&work, &home.join("work-link"));
    symlink(&home.join("Documents"), &work.join("link"));
    let now: Dt = (2026, 11, 25, 12, 0, 0, 0);
    let opts = CtxOpts {
        home: Some(home.to_string_lossy().to_string()),
        work: Some(work.to_string_lossy().to_string()),
        tmp_roots: Some(vec![tmpok.to_string_lossy().to_string()]),
        env_tmpdir: Some(Some(tmpok.to_string_lossy().to_string())),
        now: Some(now),
    };
    let ctx = make_ctx(&opts).unwrap();
    let mut t = T { base: base.clone(), home, work, tmpok, ctx, n: 0, ok: true, failed: vec![], gaps: vec![], quiet };
    crate::selftest_a::part_a(&mut t);
    crate::selftest_b::part_b(&mut t);
    crate::selftest_c::part_c(&mut t);
    let _ = std::fs::remove_dir_all(&base);
    let improved = t.gaps.iter().filter(|g| g.2 == Some(false)).count();
    let line = format!("{} 項目 {} / 止められない形・未検証の記録 {} 件(うち、いま止められるようになった物 {} 件)", t.n, if t.ok { "全部OK" } else { "失敗あり" }, t.gaps.len(), improved);
    if !quiet {
        println!("{}", line);
    }
    Ok(Report { items: t.n, failed: t.failed, gaps: t.gaps.len(), improved })
}

/// `--selftest`: 項目を印字して、終了コード(全部OKなら 0)を返す
pub fn run_cli() -> i32 {
    match run_all(false) {
        Ok(r) if r.failed.is_empty() => 0,
        Ok(_) => 1,
        Err(e) => {
            eprintln!("outside_guard: {}", e);
            1
        }
    }
}
