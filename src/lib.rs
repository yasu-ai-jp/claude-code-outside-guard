//! outside_guard: Claude Code の PreToolUse フック。プロジェクトの外にファイルやフォルダを作る・書く・移す・消すのを、実行の直前に止める。
//! A Claude Code PreToolUse hook: blocks creating / writing / moving / deleting files outside the project folder.
//!
//! 目次 / Map(入口は main.rs → cli.rs):
//!   cli.rs(引数・標準入力) / run.rs(入力→判定→記録) / decide.rs(止めるか) / targets.rs(操作の先の道) / lex.rs(コマンドの文の分け方) / expand.rs(変数の展開) /
//!   gitlist.rs(git・tar の読み方) / permit.rs(許可の一覧) / ctx.rs(前提) / pyjson.rs・pypath.rs・pystr.rs・pytables.rs(Python と同じ読み方の部品) /
//!   selftest*.rs(`--selftest` と `cargo test` が共有する試験の全項目。unix のみ)
pub mod cli;
pub mod ctx;
pub mod decide;
pub mod expand;
pub mod gitlist;
pub mod lex;
pub mod permit;
pub mod pyjson;
pub mod pypath;
pub mod pystr;
pub mod pytables;
pub mod run;
pub mod targets;
#[cfg(unix)]
pub mod selftest;
#[cfg(unix)]
pub mod selftest_a;
#[cfg(unix)]
pub mod selftest_b;
#[cfg(unix)]
pub mod selftest_c;
#[cfg(unix)]
pub mod selftest_data;
