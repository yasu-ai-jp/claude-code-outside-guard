//! git と tar の読み方(Python 版の git_readonly・tar_info)。
//! 目次: 一覧(読むだけの git のサブコマンド) / git_readonly / tar_info
use crate::pystr::{slice_from};
use std::collections::BTreeSet;

const GIT_READ_CMDS: &[&str] = &[
    "check-attr", "check-ignore", "status", "log", "diff", "show", "rev-parse", "rev-list", "describe", "blame", "shortlog", "ls-files", "ls-tree", "ls-remote", "cat-file", "grep", "show-ref",
    "for-each-ref", "name-rev", "merge-base", "count-objects", "check-ignore", "var", "version", "help", "diff-tree", "diff-files", "diff-index", "show-branch", "verify-commit", "verify-tag",
    "whatchanged",
];
const GIT_READ_BAD: &[&str] = &["--output", "-O", "--open-files-in-pager"];
const GIT_CFG_OK: &[&str] = &[
    "--get", "--get-all", "--get-regexp", "--get-urlmatch", "--get-color", "--get-colorbool", "--list", "--show-origin", "--show-scope", "--global", "--system", "--local", "--worktree", "--file",
    "--blob", "--includes", "--no-includes", "--name-only", "--null", "--type", "--bool", "--int", "--bool-or-int", "--path", "--expiry-date", "--default", "--fixed-value",
];
const GIT_CFG_VAL: &[&str] = &["-f", "--file", "--blob", "--type", "--default"];
const GIT_BR_LONG: &[&str] = &[
    "--list", "--all", "--remotes", "--verbose", "--show-current", "--contains", "--no-contains", "--merged", "--no-merged", "--points-at", "--sort", "--format", "--column", "--no-column",
    "--abbrev", "--no-abbrev", "--ignore-case", "--color", "--no-color", "--omit-empty",
];
// GIT_TAG_LONG = (GIT_BR_LONG - {...}) | {"--verify"}
const GIT_TAG_EXCLUDE: &[&str] = &["--all", "--remotes", "--verbose", "--show-current", "--abbrev", "--no-abbrev", "--color", "--no-color", "--omit-empty"];
const GIT_LIST_MODE: &[&str] = &["--list", "--contains", "--no-contains", "--merged", "--no-merged", "--points-at", "--verify"];
const GIT_VAL_REQ: &[&str] = &["--sort", "--format", "--column"];

fn starts_any(a: &str, list: &[&str]) -> bool {
    list.iter().any(|p| a.starts_with(p))
}

/// git の読むだけの形か。一覧に当たった物だけ true。迷ったら false(止める側)。
pub fn git_readonly(subcmd: &str, rest: &[String]) -> bool {
    if GIT_READ_CMDS.contains(&subcmd) {
        return !rest.iter().any(|a| starts_any(a, GIT_READ_BAD));
    }
    let first = rest.first().map(|s| s.as_str());
    match subcmd {
        "config" => {
            let mut r: Vec<&str> = vec![];
            let mut i = 0;
            while i < rest.len() {
                if GIT_CFG_VAL.contains(&rest[i].as_str()) {
                    i += 2;
                    continue;
                }
                r.push(&rest[i]);
                i += 1;
            }
            let longs: BTreeSet<&str> = r.iter().filter(|a| a.starts_with("--")).map(|a| a.split('=').next().unwrap()).collect();
            let shorts: String = r.iter().filter(|a| a.starts_with('-') && !a.starts_with("--")).map(|a| slice_from(a, 1)).collect();
            let bad_f = rest.iter().any(|a| !a.starts_with("--") && a.starts_with("-f") && a.chars().count() > 2);
            if !longs.iter().all(|l| GIT_CFG_OK.contains(l)) || shorts.chars().any(|c| !"lzf".contains(c)) || bad_f {
                return false;
            }
            if longs.iter().any(|l| ["--get", "--get-all", "--get-regexp", "--get-urlmatch", "--get-color", "--get-colorbool", "--list"].contains(l)) || shorts.contains('l') {
                return true;
            }
            let pos: Vec<&str> = r.iter().filter(|a| !a.starts_with('-')).copied().collect();
            let p0 = pos.first().copied();
            if p0 == Some("get") || p0 == Some("list") {
                return true;
            }
            pos.len() <= 1 && p0 != Some("set") && p0 != Some("unset") && p0 != Some("edit")
        }
        "branch" | "tag" => {
            let mut r: Vec<&str> = vec![];
            let mut i = 0;
            while i < rest.len() {
                if GIT_VAL_REQ.contains(&rest[i].as_str()) {
                    i += 2;
                    continue;
                }
                r.push(&rest[i]);
                i += 1;
            }
            let longs: BTreeSet<&str> = r.iter().filter(|a| a.starts_with("--")).map(|a| a.split('=').next().unwrap()).collect();
            let shorts: String = r
                .iter()
                .filter(|a| a.starts_with('-') && !a.starts_with("--") && **a != "-")
                .map(|a| slice_from(a, 1).chars().filter(|c| !crate::pystr::is_decimal(*c)).collect::<String>())
                .collect();
            let is_branch = subcmd == "branch";
            let okl_ok = |l: &&str| -> bool {
                if is_branch {
                    GIT_BR_LONG.contains(l)
                } else {
                    (GIT_BR_LONG.contains(l) && !GIT_TAG_EXCLUDE.contains(l)) || *l == "--verify"
                }
            };
            let oks = if is_branch { "lavri" } else { "lniv" };
            if !longs.iter().all(okl_ok) || !shorts.chars().all(|c| oks.contains(c)) {
                return false;
            }
            let listmode = longs.iter().any(|l| GIT_LIST_MODE.contains(l)) || shorts.contains('l') || (!is_branch && shorts.contains('v'));
            listmode || !r.iter().any(|x| !x.starts_with('-'))
        }
        "remote" => rest.is_empty() || first == Some("show") || first == Some("get-url") || rest.iter().all(|a| a == "-v" || a == "--verbose"),
        "reflog" => rest.is_empty() || first == Some("show"),
        "symbolic-ref" => rest.iter().filter(|a| !a.starts_with('-')).count() == 1 && rest.iter().all(|a| a == "-q" || a == "--quiet" || a == "--short" || !a.starts_with('-')),
        "stash" => first == Some("list") || first == Some("show"),
        "worktree" => first == Some("list"),
        "submodule" => first == Some("status") || first == Some("summary"),
        _ => false,
    }
}

/// (モードの集合 {x,c,r,u,O}, 書き出す先の書庫, -C の先の一覧)
pub fn tar_info(args: &[String]) -> (BTreeSet<char>, Option<String>, Vec<String>) {
    let mut modes: BTreeSet<char> = BTreeSet::new();
    let mut archive: Option<String> = None;
    let mut ds: Vec<String> = vec![];
    let mut i = 0;
    if let Some(cl) = args.first() {
        if !cl.starts_with('-') {
            modes = cl.chars().filter(|c| "xcruO".contains(*c)).collect();
            i = 1;
            if cl.contains('f') && args.len() > 1 {
                archive = Some(args[1].clone());
                i = 2;
            }
        }
    }
    while i < args.len() {
        let a = args[i].as_str();
        if (a == "-C" || a == "--directory") && i + 1 < args.len() {
            ds.push(args[i + 1].clone());
            i += 2;
            continue;
        }
        if let Some(v) = a.strip_prefix("--directory=") {
            ds.push(v.to_string());
        } else if a.starts_with("-C") && a.chars().count() > 2 && !a.starts_with("--") {
            ds.push(slice_from(a, 2).to_string());
        } else if let Some(v) = a.strip_prefix("--file=") {
            archive = Some(v.to_string());
        } else if a == "--extract" || a == "--get" {
            modes.insert('x');
        } else if a == "--to-stdout" {
            modes.insert('O');
        } else if a == "--create" {
            modes.insert('c');
        } else if a == "--append" || a == "--update" {
            modes.insert('r');
        } else if a == "--file" && i + 1 < args.len() {
            archive = Some(args[i + 1].clone());
            i += 2;
            continue;
        } else if a.starts_with('-') && !a.starts_with("--") && a.chars().count() > 1 {
            let body = slice_from(a, 1);
            for c in body.chars() {
                if "xcruO".contains(c) {
                    modes.insert(c);
                }
            }
            if body.contains('f') && i + 1 < args.len() {
                archive = Some(args[i + 1].clone());
                i += 2;
                continue;
            }
        }
        i += 1;
    }
    (modes, archive, ds)
}
