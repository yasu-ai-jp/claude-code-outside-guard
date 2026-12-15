//! 入口: 引数と標準入力(Python 版の main)。
//!   標準入力に JSON(tool_name・tool_input・cwd)。止める時は理由を標準エラーに書いて終了コード 2、通す時は 0。
//!   outside_guard --check "<command>" [--cwd DIR]   # このコマンドを止めるか
//!   outside_guard --selftest                          # 試験
use crate::ctx::{make_ctx, CtxOpts};
use crate::pyjson::dumps_check_payload;
use crate::pypath::{getcwd, to_bytes};
use crate::run::run;
use std::io::{Read, Write};

fn fail(msg: &str) -> i32 {
    let _ = writeln!(std::io::stderr(), "outside_guard: {}", msg);
    1
}

pub fn cli(argv: &[String]) -> i32 {
    if argv.iter().any(|a| a == "--selftest") {
        return selftest();
    }
    if let Some(i) = argv.iter().position(|a| a == "--check") {
        let cmd = match argv.get(i + 1) {
            Some(c) => c.clone(),
            None => return fail("--check needs a command"),
        };
        let cwd = match argv.iter().position(|a| a == "--cwd") {
            Some(j) => match argv.get(j + 1) {
                Some(c) => c.clone(),
                None => return fail("--cwd needs a directory"),
            },
            None => match getcwd() {
                Ok(c) => c,
                Err(e) => return fail(&format!("{}: {}", e.kind, e.msg)),
            },
        };
        let ctx = match make_ctx(&CtxOpts::default()) {
            Ok(c) => c,
            Err(e) => return fail(&format!("{}: {}", e.kind, e.msg)),
        };
        let (rc, err) = run(&dumps_check_payload(&cmd, &cwd), &ctx);
        let mut o = to_bytes(if err.is_empty() { "allowed / 通します" } else { err.as_str() });
        o.push(b'\n');
        let _ = std::io::stdout().write_all(&o);
        return rc;
    }
    let mut buf = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut buf);
    let raw = match String::from_utf8(buf) {
        Ok(s) => s,
        Err(_) => return fail("standard input is not valid UTF-8"),
    };
    let ctx = match make_ctx(&CtxOpts::default()) {
        Ok(c) => c,
        Err(e) => return fail(&format!("{}: {}", e.kind, e.msg)),
    };
    let (rc, err) = run(&raw, &ctx);
    if !err.is_empty() {
        let mut o = to_bytes(&err);
        o.push(b'\n');
        let _ = std::io::stderr().write_all(&o);
    }
    rc
}

#[cfg(unix)]
fn selftest() -> i32 {
    crate::selftest::run_cli()
}
#[cfg(not(unix))]
fn selftest() -> i32 {
    fail("--selftest is not supported on Windows (it builds symlinks); run it on macOS or Linux")
}
