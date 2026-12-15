//! 部品の小さな試験(Python と同じ読み方になっているか)。
use outside_guard::permit::from_iso;
use outside_guard::pyjson::loads;
use outside_guard::pystr::{repr_float, repr_str};

#[test]
fn from_iso_python310() {
    assert_eq!(from_iso("2026-11-25"), Some((2026, 11, 25, 0, 0, 0, 0)));
    assert_eq!(from_iso("2026-11-25 12:30"), Some((2026, 11, 25, 12, 30, 0, 0)));
    assert_eq!(from_iso("2026-11-25T12:00:00.500"), Some((2026, 11, 25, 12, 0, 0, 500000)));
    assert_eq!(from_iso("2026-11-25T12:00:00.5"), None);
    assert_eq!(from_iso("2026-11-25T12:00:00Z"), None);
    assert_eq!(from_iso("2026-11-25T24:00"), None);
    assert_eq!(from_iso("2026-02-30"), None);
    assert_eq!(from_iso("20261125"), None);
}

#[test]
fn json_errors_match_python() {
    let m = |s: &str| loads(s, 993).unwrap_err().msg;
    assert_eq!(m(""), "Expecting value: line 1 column 1 (char 0)");
    assert_eq!(m("{\"a\" 1}"), "Expecting ':' delimiter: line 1 column 6 (char 5)");
    assert_eq!(m("1 2"), "Extra data: line 1 column 3 (char 2)");
    assert_eq!(m("\"abc"), "Unterminated string starting at: line 1 column 1 (char 0)");
    assert_eq!(m("\t{\"a\":\n1,\n\"b\" x}"), "Expecting ':' delimiter: line 3 column 5 (char 14)");
    assert!(loads("NaN", 993).is_ok());
}

#[test]
fn repr_like_python() {
    assert_eq!(repr_float(1e16), "1e+16");
    assert_eq!(repr_float(1.5), "1.5");
    assert_eq!(repr_float(0.00001), "1e-05");
    assert_eq!(repr_float(100.0), "100.0");
    assert_eq!(repr_str("it's"), "\"it's\"");
    assert_eq!(repr_str("a\nb"), "'a\\nb'");
}

#[cfg(unix)]
#[test]
fn find_without_start_path_checks_cwd() {
    use outside_guard::ctx::{make_ctx, CtxOpts};
    let base = std::fs::canonicalize(std::env::temp_dir()).unwrap().join(format!("og_units_{}", std::process::id()));
    let (home, work) = (base.join("home"), base.join("work"));
    std::fs::create_dir_all(home.join("Documents")).unwrap();
    std::fs::create_dir_all(&work).unwrap();
    let ctx = make_ctx(&CtxOpts {
        home: Some(home.to_string_lossy().to_string()),
        work: Some(work.to_string_lossy().to_string()),
        tmp_roots: Some(vec![]),
        env_tmpdir: Some(None),
        now: Some((2026, 1, 1, 0, 0, 0, 0)),
    })
    .unwrap();
    let run = |cmd: &str, cwd: &std::path::Path| {
        let raw = format!("{{\"tool_name\": \"Bash\", \"tool_input\": {{\"command\": {}}}, \"cwd\": {}}}", outside_guard::pyjson::quote(cmd), outside_guard::pyjson::quote(&cwd.to_string_lossy()));
        outside_guard::run::run(&raw, &ctx).0
    };
    assert_eq!(run("find -name x -delete", &home), 2);
    assert_eq!(run("find -name x -delete", &work), 0);
    assert_eq!(run("find -name x", &home), 0);
    let _ = std::fs::remove_dir_all(&base);
}

#[cfg(unix)]
mod fs_cases {
    use outside_guard::ctx::{make_ctx, Ctx, CtxOpts};
    use std::path::{Path, PathBuf};

    fn setup(tag: &str) -> (PathBuf, PathBuf, PathBuf, Ctx) {
        let base = std::fs::canonicalize(std::env::temp_dir()).unwrap().join(format!("og_{}_{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (home, work) = (base.join("home"), base.join("work"));
        std::fs::create_dir_all(home.join("Documents")).unwrap();
        std::fs::create_dir_all(work.join(".claude")).unwrap();
        let ctx = make_ctx(&CtxOpts {
            home: Some(home.to_string_lossy().to_string()),
            work: Some(work.to_string_lossy().to_string()),
            tmp_roots: Some(vec![]),
            env_tmpdir: Some(None),
            now: Some((2026, 1, 1, 0, 0, 0, 0)),
        })
        .unwrap();
        (base, home, work, ctx)
    }
    fn rc(ctx: &Ctx, cmd: &str, cwd: &Path) -> i32 {
        let raw = format!("{{\"tool_name\": \"Bash\", \"tool_input\": {{\"command\": {}}}, \"cwd\": {}}}", outside_guard::pyjson::quote(cmd), outside_guard::pyjson::quote(&cwd.to_string_lossy()));
        outside_guard::run::run(&raw, ctx).0
    }

    #[test]
    fn find_options_before_start_path() {
        let (base, home, work, ctx) = setup("find");
        assert_eq!(rc(&ctx, &format!("find -P {}/Documents -delete", home.display()), &work), 2);
        assert_eq!(rc(&ctx, &format!("find -H -L -O2 -D tree {}/Documents -name x -delete", home.display()), &work), 2);
        assert_eq!(rc(&ctx, "find -P -name x -delete", &home), 2);
        assert_eq!(rc(&ctx, "find -P . -name x -delete", &work), 0);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn sed_in_place_forms() {
        let (base, home, work, ctx) = setup("sed");
        let d = format!("{}/Documents/a", home.display());
        for c in ["sed -Ei s/a/b/ D", "sed -ni 1p D", "sed -i.bak s/a/b/ D", "sed --in-place s/a/b/ D", "sed --in s/a/b/ D", "sed -i --expression=s/a/b/ D", "sed -Ei -e s/a/b/ D", "sed -ie s/a/b/ D"] {
            assert_eq!(rc(&ctx, &c.replace('D', &d), &work), 2, "{}", c);
        }
        for c in ["sed -l -i s/a/b/ D", "sed -l 5 -i s/a/b/ D", "sed -I .bak s/a/b/ D", "sed -li s/a/b/ D", "sed --line-length -i s/a/b/ D"] {
            assert_eq!(rc(&ctx, &c.replace('D', &d), &work), 2, "{}", c);
        }
        for c in ["sed -n 1p D", "sed -E s/a/b/ D", "sed --expression=s/a/b/ D"] {
            assert_eq!(rc(&ctx, &c.replace('D', &d), &work), 0, "{}", c);
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn permit_tilde_user_is_not_accepted() {
        let (base, home, work, ctx) = setup("permit");
        std::fs::create_dir_all(home.join("Documents/a/b/c")).unwrap();
        let w = |path: &str| {
            std::fs::write(&ctx.permit, format!("{{\"allow\": [{{\"path\": \"{}\", \"approval\": \"ok\", \"date\": \"2099-01-01\"}}]}}", path)).unwrap();
        };
        let cmd = format!("mkdir {}/Documents/a/b/c/x", home.display());
        w("~/Documents/a/b/c");
        assert_eq!(rc(&ctx, &cmd, &work), 0);
        w("~Documents/a/b/c"); // ホームの後ろへ名前をつなげて読まない
        assert_eq!(rc(&ctx, &cmd, &work), 2);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn existing_log_with_wide_mode_is_tightened() {
        use std::os::unix::fs::PermissionsExt;
        let (base, home, work, ctx) = setup("log");
        std::fs::create_dir_all(work.join(".claude/outside_guard")).unwrap();
        let log = PathBuf::from(&ctx.log);
        std::fs::write(&log, "").unwrap();
        std::fs::set_permissions(&log, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(rc(&ctx, "mkdir ~/x", &work), 2);
        assert_eq!(std::fs::metadata(&log).unwrap().permissions().mode() & 0o777, 0o600);
        assert!(!std::fs::read_to_string(&log).unwrap().is_empty());
        let _ = home;
        let _ = std::fs::remove_dir_all(&base);
    }

    fn write_rc(ctx: &Ctx, file_path: &str, content: &str, cwd: &Path) -> i32 {
        let raw = format!(
            "{{\"tool_name\": \"Write\", \"tool_input\": {{\"file_path\": {}, \"content\": {}}}, \"cwd\": {}}}",
            outside_guard::pyjson::quote(file_path),
            outside_guard::pyjson::quote(content),
            outside_guard::pyjson::quote(&cwd.to_string_lossy())
        );
        outside_guard::run::run(&raw, ctx).0
    }

    #[test]
    fn reserved_char_in_content_does_not_hide_the_write_target() {
        let (base, home, work, ctx) = setup("resv");
        let outside = format!("{}/Documents/a.txt", home.display());
        assert_eq!(write_rc(&ctx, &outside, "x\u{10FF80}y", &work), 2); // 本文に予約文字があっても、外への書き込みは止める
        assert_eq!(write_rc(&ctx, &format!("{}/ok.txt", work.display()), "x\u{10FF80}y", &work), 0);
        assert_eq!(write_rc(&ctx, &format!("{}/\u{10FF80}.txt", work.display()), "x", &work), 0); // 書き先に予約文字があれば、判定できない物として通す
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn log_name_that_is_a_symlink_inside_the_project_is_not_followed() {
        use std::os::unix::fs::PermissionsExt;
        let (base, _home, work, ctx) = setup("loglink");
        std::fs::create_dir_all(work.join(".claude/outside_guard")).unwrap();
        let other = work.join("other.txt");
        std::fs::write(&other, "keep\n").unwrap();
        std::fs::set_permissions(&other, std::fs::Permissions::from_mode(0o644)).unwrap();
        std::os::unix::fs::symlink(&other, &ctx.log).unwrap();
        assert_eq!(rc(&ctx, "mkdir ~/x", &work), 2); // 判定は変わらない
        assert_eq!(std::fs::read_to_string(&other).unwrap(), "keep\n"); // リンク先には何も足さない
        assert_eq!(std::fs::metadata(&other).unwrap().permissions().mode() & 0o777, 0o644); // 権限も変えない
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn find_files0_from_list_is_checked() {
        let (base, home, work, ctx) = setup("files0");
        let outside = format!("{}/Documents", home.display());
        std::fs::write(work.join("l_out"), format!("{}\0", outside)).unwrap();
        std::fs::write(work.join("l_in"), "sub\0").unwrap();
        assert_eq!(rc(&ctx, "find -files0-from l_out -delete", &work), 2);
        assert_eq!(rc(&ctx, "find -files0-from l_in -delete", &work), 0);
        assert_eq!(rc(&ctx, "find -files0-from nothing -delete", &work), 2); // 読めない一覧は、起点が分からないので止める
        assert_eq!(rc(&ctx, "find -files0-from - -delete", &work), 2);
        assert_eq!(rc(&ctx, "find -files0-from l_out -name x", &work), 0); // 読むだけは通す
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn relative_write_after_a_cd_from_outside_is_judged_at_both_places() {
        let (base, _home, work, ctx) = setup("failcd");
        let outside = base.join("home"); // cwd がプロジェクトの外
        let c = format!("cd {}/sub; touch f", work.display());
        assert_eq!(rc(&ctx, &c, &outside), 2); // cd が失敗しても後ろが実行されうる: 移動前の外の場所でも見る
        assert_eq!(rc(&ctx, "touch f", &work), 0);
        assert_eq!(rc(&ctx, &format!("cd {}/sub; touch f", work.display()), &work), 0); // プロジェクトの中から始めた cd は今までどおり
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn dotdot_after_a_symlink_is_applied_after_the_link_is_resolved() {
        let (base, home, work, ctx) = setup("dotdot");
        let deep = home.join("Documents/a/b");
        std::fs::create_dir_all(&deep).unwrap();
        std::os::unix::fs::symlink(&deep, work.join("lnk")).unwrap();
        assert_eq!(rc(&ctx, "mkdir lnk/../x", &work), 2); // 実際には home/Documents/a/x を作る
        assert_eq!(rc(&ctx, "mkdir sub/../x", &work), 0);
        assert_eq!(rc(&ctx, "cd lnk; mkdir x", &work), 2);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn cp_into_a_folder_checks_the_file_it_really_overwrites() {
        let (base, home, work, ctx) = setup("cplink");
        let target = home.join("Documents/t.txt");
        std::fs::write(&target, "t").unwrap();
        std::fs::create_dir_all(work.join("d")).unwrap();
        std::os::unix::fs::symlink(&target, work.join("d/a")).unwrap();
        std::fs::write(work.join("a"), "a").unwrap();
        std::fs::write(work.join("b"), "b").unwrap();
        assert_eq!(rc(&ctx, "cp a d", &work), 2);
        assert_eq!(rc(&ctx, "cp a d/", &work), 2);
        assert_eq!(rc(&ctx, "cp -t d a", &work), 2);
        assert_eq!(rc(&ctx, "cp b d", &work), 0);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_sed_in_place_with_empty_suffix() {
        let (base, home, work, ctx) = setup("sedmac");
        let d = format!("{}/Documents/a", home.display());
        assert_eq!(rc(&ctx, "sed -i '' '/x/d' f", &work), 0); // 書き先は f(プロジェクトの中)。式の '/x/d' を外の道と取り違えない
        assert_eq!(rc(&ctx, &format!("sed -i '' -e '/x/d' {}", d), &work), 2);
        assert_eq!(rc(&ctx, &format!("sed -i '' '/x/d' {}", d), &work), 2);
        let _ = std::fs::remove_dir_all(&base);
    }

    // macOS(APFS)は UTF-8 でない名前のフォルダを作れないので、Linux だけで走らせる
    #[cfg(target_os = "linux")]
    #[test]
    fn non_utf8_symlink_target_is_followed_byte_exact() {
        use std::os::unix::ffi::OsStrExt;
        let (base, home, work, ctx) = setup("bytes");
        // work/lnk -> <home>/Documents/<0xFF>(UTF-8 でない名前)、その名前が home の外ではなく中を指す別のリンク
        let odd = std::ffi::OsStr::from_bytes(b"d\xff");
        std::fs::create_dir_all(home.join("Documents").join(odd)).unwrap();
        std::os::unix::fs::symlink(home.join("Documents").join(odd), work.join("lnk")).unwrap();
        assert_eq!(rc(&ctx, "touch lnk/f", &work), 2);
        let _ = std::fs::remove_dir_all(&base);
    }
}

#[cfg(unix)]
#[test]
fn non_utf8_names_roundtrip_without_change() {
    use outside_guard::pypath::{os_to_string, string_to_os, to_bytes};
    use std::os::unix::ffi::OsStrExt;
    let raw: &[u8] = b"/a/\xff\xfe/b\xc3\xa9/\xe3\x81";
    let s = os_to_string(std::ffi::OsStr::from_bytes(raw));
    assert_eq!(to_bytes(&s), raw);
    assert_eq!(string_to_os(&s).as_bytes(), raw);
}

#[cfg(unix)]
#[test]
fn fifo_log_and_permit_do_not_block_and_reserved_chars_are_undecidable() {
    use outside_guard::ctx::{make_ctx, CtxOpts};
    let base = std::fs::canonicalize(std::env::temp_dir()).unwrap().join(format!("og_fifo_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (home, work) = (base.join("home"), base.join("work"));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(work.join(".claude/outside_guard")).unwrap();
    let ctx = make_ctx(&CtxOpts {
        home: Some(home.to_string_lossy().to_string()),
        work: Some(work.to_string_lossy().to_string()),
        tmp_roots: Some(vec![]),
        env_tmpdir: Some(None),
        now: Some((2026, 1, 1, 0, 0, 0, 0)),
    })
    .unwrap();
    for p in [&ctx.log, &ctx.permit] {
        let c = std::ffi::CString::new(p.as_str()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
    }
    let run = |cmd: &str| {
        let raw = format!("{{\"tool_name\": \"Bash\", \"tool_input\": {{\"command\": {}}}, \"cwd\": {}}}", outside_guard::pyjson::quote(cmd), outside_guard::pyjson::quote(&work.to_string_lossy()));
        outside_guard::run::run(&raw, &ctx).0
    };
    assert_eq!(run("mkdir ~/x"), 2); // 名前付きパイプでも待たずに止める
    assert_eq!(run("mkdir \u{10FF80}x/../../y"), 0); // 予約している文字が入っていれば、判定できない物として通す
    let _ = std::fs::remove_dir_all(&base);
}
