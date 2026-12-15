//! 判定の前提(Python 版の make_ctx)と、いまの日時。
//! 目次: Ctx / CtxOpts / expanduser / now_local / make_ctx
use crate::pypath::{dirname, realpath, PyErr};

pub const LOG_REL: &str = ".claude/outside_guard/blocked.jsonl";
pub const PERMIT_REL: &str = ".claude/outside_guard_permit.json";

/// 日時(Python の naive な datetime)。大小は (年, 月, 日, 時, 分, 秒, マイクロ秒) の並びで比べる。
pub type Dt = (i32, u32, u32, u32, u32, u32, u32);

#[derive(Clone)]
pub struct Ctx {
    pub home: String,
    pub work: String,
    pub allow: Vec<String>,
    pub tmpdir: Option<String>, // make_ctx を作ったときの環境変数 TMPDIR(空なら None)
    pub now: Dt,
    pub permit: String,
    pub log: String,
}

/// make_ctx の引数(試験が仮のホーム・仮のプロジェクトを渡す)。None は「いつもの決め方」
#[derive(Default, Clone)]
pub struct CtxOpts {
    pub home: Option<String>,
    pub work: Option<String>,
    pub tmp_roots: Option<Vec<String>>,
    /// 環境変数 TMPDIR の代わりに使う値。外側が None なら本物の環境変数
    pub env_tmpdir: Option<Option<String>>,
    pub now: Option<Dt>,
}

#[cfg(unix)]
fn pw_dir() -> Option<String> {
    unsafe {
        let pw = libc::getpwuid(libc::getuid());
        if pw.is_null() || (*pw).pw_dir.is_null() {
            return None;
        }
        Some(crate::pypath::os_to_string(std::os::unix::ffi::OsStrExt::from_bytes(std::ffi::CStr::from_ptr((*pw).pw_dir).to_bytes())))
    }
}
#[cfg(not(unix))]
fn pw_dir() -> Option<String> {
    None
}

/// os.path.expanduser("~")
fn expanduser() -> Result<String, PyErr> {
    #[cfg(unix)]
    let var = std::env::var_os("HOME");
    #[cfg(not(unix))]
    let var = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"));
    let userhome = match var {
        Some(h) => crate::pypath::os_to_string(&h),
        None => match pw_dir() {
            Some(d) => d,
            // ホームが分からないまま「~」を今の場所から解くと、判定の前提が崩れる。初期化の失敗として止める(README の終了コード 1)
            None => return Err(PyErr::new("OSError", "cannot resolve the home folder (HOME is not set and the user database has no entry)")),
        },
    };
    let u = userhome.trim_end_matches('/').to_string();
    Ok(if u.is_empty() { "/".to_string() } else { u })
}

#[cfg(unix)]
pub fn now_local() -> Dt {
    unsafe {
        let mut tv: libc::timeval = std::mem::zeroed();
        libc::gettimeofday(&mut tv, std::ptr::null_mut());
        let t: libc::time_t = tv.tv_sec;
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        (tm.tm_year + 1900, (tm.tm_mon + 1) as u32, tm.tm_mday as u32, tm.tm_hour as u32, tm.tm_min as u32, tm.tm_sec as u32, tv.tv_usec as u32)
    }
}

#[cfg(windows)]
pub fn now_local() -> Dt {
    #[repr(C)]
    #[derive(Default)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    extern "system" {
        fn GetLocalTime(lp: *mut SystemTime);
    }
    let mut st = SystemTime::default();
    unsafe { GetLocalTime(&mut st) };
    (st.year as i32, st.month as u32, st.day as u32, st.hour as u32, st.minute as u32, st.second as u32, st.milliseconds as u32 * 1000)
}

pub fn iso_seconds(d: &Dt) -> String {
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", d.0, d.1, d.2, d.3, d.4, d.5)
}

/// このプログラム自身の置き場から、プロジェクトの根(`.claude/hooks/` の2つ上)を決める。
/// Python 版が `Path(__file__).resolve().parent.parent.parent` で決めるのと同じ(環境変数では動かせない)。
/// 自分の置き場が分からないときは Err(現在地をプロジェクトの根にしてしまわないため、初期化の失敗として止める)。
pub fn exe_project_root() -> Result<String, PyErr> {
    let exe = std::env::current_exe().map_err(|e| PyErr::new("OSError", format!("cannot locate the outside_guard executable: {}", e)))?;
    let exe = std::fs::canonicalize(&exe).map_err(|e| PyErr::new("OSError", format!("cannot resolve the outside_guard executable path: {}", e)))?;
    let mut p: &std::path::Path = &exe;
    for _ in 0..3 {
        p = p.parent().unwrap_or(p);
    }
    Ok(crate::pypath::os_to_string(p.as_os_str()))
}

pub fn make_ctx(o: &CtxOpts) -> Result<Ctx, PyErr> {
    let home = match o.home.as_deref() {
        Some(h) if !h.is_empty() => realpath(h)?,
        _ => realpath(&expanduser()?)?,
    };
    let work = match o.work.as_deref() {
        Some(w) if !w.is_empty() => realpath(w)?,
        _ => realpath(&exe_project_root()?)?,
    };
    let tmpdir: Option<String> = match &o.env_tmpdir {
        Some(v) => v.clone(),
        None => std::env::var_os("TMPDIR").map(|v| crate::pypath::os_to_string(&v)),
    }
    .filter(|s| !s.is_empty());
    let tmp: Vec<String> = match &o.tmp_roots {
        Some(t) => t.clone(),
        None => {
            let mut t: Vec<String> = vec!["/tmp".into(), "/private/tmp".into(), "/private/var/folders".into()];
            if let Some(d) = &tmpdir {
                t.push(d.clone());
            }
            t
        }
    };
    let mut allow: Vec<String> = vec![work.clone(), format!("{}/.claude", home), "/dev".to_string()];
    for t in &tmp {
        allow.push(realpath(t)?);
    }
    let mut allow2 = vec![];
    for a in &allow {
        allow2.push(realpath(a)?);
    }
    let _ = dirname; // (許可の判定で使う)
    Ok(Ctx { permit: format!("{}/{}", work, PERMIT_REL), log: format!("{}/{}", work, LOG_REL), home, work, allow: allow2, tmpdir, now: o.now.unwrap_or_else(now_local) })
}
