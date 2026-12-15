# outside_guard — keep Claude Code inside your project

[日本語](README.ja.md)

A Claude Code hook that stops the agent from creating, changing or deleting files outside your project, right before the command runs.

Built in Rust: a single binary with no runtime dependencies (no Python or other runtime to install), and it starts fast.

### Download

Each [Release](https://github.com/yasu-ai-jp/claude-code-outside-guard/releases), once published, carries these prebuilt binaries:

| Platform | File |
|---|---|
| macOS (Apple silicon) | `outside_guard-macos-arm64` |
| macOS (Intel) | `outside_guard-macos-x86_64` |
| Linux (x86_64, static) | `outside_guard-linux-x86_64` |
| Windows (x86_64) | `outside_guard-windows-x86_64.exe` (download for trying only: setting it up as a hook is not supported on Windows, see [What it cannot stop](#what-it-cannot-stop-stated-plainly)) |

One-line install into the current project, macOS and Linux (run it in the project root; pick the file for your machine):

```sh
# macOS (Apple silicon)
t=; d=.claude/hooks; [ ! -L .claude ] && [ ! -L "$d" ] && mkdir -p "$d" && [ ! -L .claude ] && [ ! -L "$d" ] && [ ! -d "$d/outside_guard" ] && t=$(mktemp "$d/.outside_guard.XXXXXX") && curl -fsSL https://github.com/yasu-ai-jp/claude-code-outside-guard/releases/latest/download/outside_guard-macos-arm64 -o "$t" && chmod 755 "$t" && mv -f "$t" "$d/outside_guard" || { [ -n "$t" ] && rm -f "$t"; false; }
# macOS (Intel)
t=; d=.claude/hooks; [ ! -L .claude ] && [ ! -L "$d" ] && mkdir -p "$d" && [ ! -L .claude ] && [ ! -L "$d" ] && [ ! -d "$d/outside_guard" ] && t=$(mktemp "$d/.outside_guard.XXXXXX") && curl -fsSL https://github.com/yasu-ai-jp/claude-code-outside-guard/releases/latest/download/outside_guard-macos-x86_64 -o "$t" && chmod 755 "$t" && mv -f "$t" "$d/outside_guard" || { [ -n "$t" ] && rm -f "$t"; false; }
# Linux (x86_64)
t=; d=.claude/hooks; [ ! -L .claude ] && [ ! -L "$d" ] && mkdir -p "$d" && [ ! -L .claude ] && [ ! -L "$d" ] && [ ! -d "$d/outside_guard" ] && t=$(mktemp "$d/.outside_guard.XXXXXX") && curl -fsSL https://github.com/yasu-ai-jp/claude-code-outside-guard/releases/latest/download/outside_guard-linux-x86_64 -o "$t" && chmod 755 "$t" && mv -f "$t" "$d/outside_guard" || { [ -n "$t" ] && rm -f "$t"; false; }
```
The file is created under a fresh temporary name next to the target and then renamed over it: a failed download leaves the existing version in place, no fixed temporary name is used, and `mv` replaces a symlink itself instead of writing through it. It refuses to run if `.claude`, `.claude/hooks` or the final `outside_guard` name is a symlink to a folder (it checks before creating anything).

```powershell
# Windows (PowerShell): download only, for trying it. Setting it up as a hook is for macOS and Linux (see Install)
$d="$env:LOCALAPPDATA\outside_guard"; New-Item -ItemType Directory -Force $d -ErrorAction Stop | Out-Null; $t=Join-Path $d ("outside_guard." + [guid]::NewGuid() + ".tmp"); try { Invoke-WebRequest https://github.com/yasu-ai-jp/claude-code-outside-guard/releases/latest/download/outside_guard-windows-x86_64.exe -UseBasicParsing -OutFile $t -ErrorAction Stop; if (Test-Path -LiteralPath (Join-Path $d "outside_guard.exe") -PathType Container) { throw "outside_guard.exe is a folder" }; Move-Item -LiteralPath $t -Destination (Join-Path $d "outside_guard.exe") -Force -ErrorAction Stop } finally { Remove-Item -LiteralPath $t -ErrorAction SilentlyContinue }
```
On Windows the file lands in `%LOCALAPPDATA%\outside_guard\outside_guard.exe`; run it by its full path.

Check it from the project root: `.claude/hooks/outside_guard --selftest` (macOS and Linux). The hook's `command` in `settings.json` uses the full path too ([Install](#install)), so nothing has to be on `PATH`.

Then add the hook to `.claude/settings.json` on macOS or Linux ([Install](#install)).

![demo](assets/demo.gif)

The screen above is real output from running the hook with `--check` (paths are examples). It was recorded with the earlier Python version of this tool; the Rust version prints the same text.

## Why
Claude Code works in your project folder, but a single command such as `rm -rf ~/Documents/old` or `mkdir ../x` can reach files outside it. `outside_guard` reads each Write / Edit / Bash call before it runs and blocks the ones that would write outside the project. The agent gets a short reason back and can redo the work inside the project or ask you first.

- One Rust binary, no runtime to install (no Python needed). No network
- macOS and Linux (WSL runs as Linux). See [What it cannot stop](#what-it-cannot-stop-stated-plainly) for Windows
- A fence against mistakes, not a security boundary. The limits are listed in full below

## Quick start
1. Put the `outside_guard` binary in `<project>/.claude/hooks/` (see [Download](#download), or [build it yourself](#build-from-source))
2. Add the PreToolUse hook from [Install](#install) to `.claude/settings.json`
3. Run `.claude/hooks/outside_guard --selftest` (macOS and Linux)

To try one command without Claude: `.claude/hooks/outside_guard --check "mkdir ~/x"` (exit code 2 = blocked).

## What a block looks like
When Claude tries `rm -rf ~/Documents/old`, or `mkdir ../x` from the project root, the command does not run and this reason goes back to Claude (the hook's own bilingual text; paths are examples):

```
Blocked / 止めました: outside the project / プロジェクトの外を触ろうとしています (rm: /home/you/Documents/old)
Rule: the AI may not create or change files outside this project; each outside path needs the owner's explicit permission. / 決まり: AI はこのプロジェクトの外にファイルやフォルダを作らない・変えない。外は1件ごとに持ち主の許可が要ります。
To allow it: ask the owner, then have them add path / approval / date to .claude/outside_guard_permit.json (the allow list cannot be overridden by environment variables). Or keep the work inside the project or /tmp. / 通すには: 持ち主に許可を取り、.claude/outside_guard_permit.json に path・approval・date を書いてもらってください(許可の一覧は環境変数で上書きできません)。プロジェクトの中か /tmp で済む形にできるなら、そちらへ。
```

For `mkdir ../x` the parentheses on the first line read `(mkdir: /home/you/projects/x)`. Claude then either keeps the work inside the project (or `/tmp`) or asks you for permission. Each block is logged to `.claude/outside_guard/blocked.jsonl` (when the log location is writable).

## How it works
It is a Claude Code PreToolUse hook. Before a tool runs, it reads the call and decides whether the call would create, write, move or delete files outside your project folder. On a block it writes the reason to stderr and exits with code 2, and the reason goes back to Claude.

### What it checks
Main forms it looks at (examples, not a promise to cover every way of writing a command):

| Kind | Forms |
|---|---|
| File tools | write targets of Write / Edit / MultiEdit / NotebookEdit |
| Basic shell commands | `mkdir touch cp mv rm rmdir ln tee install rsync ditto sed -i`, `find -delete/-exec`, `sort -o`, redirect targets (`> >> >|`) |
| `rsync` extras | the `--log-file` target, the sources under `--remove-source-files`, and the `--backup-dir` / `--partial-dir` / `--temp-dir` (`-T`) directories; relative ones are counted from the destination, and for `--temp-dir` also from the current directory; `-Tdir` written as one word is checked too |
| `dd` | the `of=` target (only when the output path can be resolved; `of=~/…` is not checked) |
| `find` output files | `-fprint` / `-fprint0` / `-fprintf` / `-fls` (GNU find syntax; not in macOS find) |
| Archives | `tar c` (archive output), `tar x` (every `-C` is checked; not with `-O`, which only prints to stdout), `zip`, `unzip` (except listing / testing / stdout / comment modes: `-l -v -t -p -z -Z`) |
| Downloads and copies | `curl -o`, `wget -O`, `docker cp <container>:<path> <host path>` |
| git | `git worktree add`; `git clone` / `git init` (judged by the destination they create, not by `-C`); other subcommands when `-C` (or a `cd`) points outside: only forms on its read-only list pass (`status`, `log`, `diff`, `show`, reading `config`, `branch` / `tag` listings, …) and everything else is blocked, including subcommands not on the list; `git config --global/--system` writes are blocked even without `-C` |

It resolves `~`, `$HOME`, `VAR=value` in the same command, relative paths after `cd`, and the inside of `bash -c '…'`, `eval`, `find -exec …`, `xargs …`.

### What it always allows
- Read-only commands (`ls cat grep find …`)
- The project itself
- `/tmp`, `/private/tmp`, `/private/var/folders`, the path in `TMPDIR` at start-up and everything under it, `/dev`, `~/.claude`

Two notes:
- `git status` can update `.git/index` under some conditions; that is git's own behaviour, not creating files elsewhere, so it counts as read-only
- The hook does not tell whether the `TMPDIR` folder is a temporary folder. Point `TMPDIR` to a dedicated temporary directory

## What it touches
- Reads `.claude/outside_guard_permit.json` (your allow list; treated as empty if missing)
- Writes only `.claude/outside_guard/blocked.jsonl` (a log of blocked calls, plus calls it could not judge and its own internal errors, which are allowed through). `--selftest` creates its test data in a temporary folder. No network. Nothing else is modified
- The log is written only when its location is writable and stays inside the project (if `.claude/outside_guard/` is a symlink pointing outside, or the log file itself is a symlink (even one that points inside the project), or the log file has hard links, nothing is logged). These checks run just before the log is opened, not atomically: they do not protect against someone swapping links at the same moment, and the hard-link check does not work on Windows. A newly created log gets the Unix mode 0600 (owner only; on macOS an ACL can still let other users read it, see the limits below), and an existing log with wider permissions is tightened to 0600 before anything is written (if that fails, nothing is written); it may hold command text, so keep it private. If it cannot be written, the block / allow decision is the same
- The log may contain paths and command text as typed. Do not commit `.claude/outside_guard/`; adding the line `.claude/outside_guard/` to `.gitignore` is the easy way
- If it cannot decide, or the hook itself crashes, it lets the call through and logs it as `allowed (undecidable)` / `crashed (allowed)` (so a broken hook never stops your work). What gets logged is input it could not read, such as a variable whose value is unknown, an unclosed quote, or a Write / Edit call with no file path. Forms it never looks into (`python3 -c`, `npm test`) leave no log. Errors that happen before judging starts are not logged: if the program cannot find its own file, cannot resolve the home folder, or standard input is not valid UTF-8, it prints one line to standard error and exits with code 1. Claude Code treats that as a non-blocking error, so the call goes ahead

## Install
The steps below are for macOS and Linux. Setting the hook up on Windows (including PowerShell) is not supported.

1. Create the folder if it does not exist (`mkdir -p <project>/.claude/hooks`), then put the hook binary, `outside_guard`, in `<project>/.claude/hooks/` (the project root is two levels above `.claude/hooks/`; the binary works out the root from where it is, so it must live there). On Windows the file is `outside_guard.exe`. Do not run it from `~/.cargo/bin` (where `cargo install` puts it): your home folder would become the "project".
2. Add this to `.claude/settings.json`:
```json
{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Write|Edit|MultiEdit|NotebookEdit|Bash",
        "hooks": [
          { "type": "command", "command": "\"$CLAUDE_PROJECT_DIR/.claude/hooks/outside_guard\"", "timeout": 10 }
        ]
      }
    ]
  }
}
```
3. Check it works (macOS and Linux):
```
.claude/hooks/outside_guard --selftest
```

`--check "mkdir ~/x"` tests a single command (exit code 2 = blocked). It also writes to the log when it blocks or cannot decide; ordinary allowed calls are not logged.

### Build from source
```
git clone https://github.com/yasu-ai-jp/claude-code-outside-guard.git
cd claude-code-outside-guard
cargo build --release
t=; p=/path/to/project; d="$p/.claude/hooks"; [ ! -L "$p/.claude" ] && [ ! -L "$d" ] && mkdir -p "$d" && [ ! -L "$p/.claude" ] && [ ! -L "$d" ] && [ ! -d "$d/outside_guard" ] && t=$(mktemp "$d/.outside_guard.XXXXXX") && cp target/release/outside_guard "$t" && chmod 755 "$t" && mv -f "$t" "$d/outside_guard" || { [ -n "$t" ] && rm -f "$t"; false; }
```
On macOS and Linux, `cargo test` runs the same 519 self-test items as `--selftest` (the shared self-test is not built on Windows). (`cargo install --git https://github.com/yasu-ai-jp/claude-code-outside-guard` also builds it, but the binary then has to be copied from `~/.cargo/bin` into `<project>/.claude/hooks/`.)

## Allow an outside path (only when the owner decides)
Copy `outside_guard_permit.example.json` (an empty list, `{"allow": []}`) to `.claude/outside_guard_permit.json` and add only the paths the owner has approved, in this format:
```json
{"allow": [{"path": "/home/you/projects/other", "approval": "the owner's approval, quoted", "date": "2026-01-01", "expires": "2026-01-01T23:59:59"}]}
```
Replace `date` and `expires` with the day the owner approved and the end of the approval.

| Field | Rule |
|---|---|
| `path` | An absolute path or one starting with `~/` (a relative path is ignored). It also covers everything under that folder. Too-broad paths are invalid: home itself, the parent of home (e.g. `/home`, whatever its depth), `/`, and any path that resolves to fewer than 3 levels, even outside home (e.g. `/opt/example`) |
| `approval` | An empty `approval` is invalid |
| `date` / `expires` | One of the two is required. If `expires` is omitted, the approval lasts until the end of `date`. Entries past `expires` are not honoured |

`expires` is local time without a time zone, read the way Python 3.10's `datetime.fromisoformat` reads it (the same accepted forms; write `YYYY-MM-DDTHH:MM:SS`; a space instead of `T` also works, and a date alone such as `2026-01-01` means 00:00 at the start of that day, not its end; an entry with a time zone such as `Z` or `+09:00` is treated as invalid). Fractions of a second must have exactly 3 or 6 digits; forms that only Python 3.11 and later accept (for example 1 digit) are invalid here, so when moving from the Python version, rewrite such `expires` values as `YYYY-MM-DDTHH:MM:SS`.

The allow list cannot be overridden by environment variables (the path in `TMPDIR` at start-up and everything under it are allowed; there is no other override by design).

## Uninstall
If you downloaded the Windows file for trying it, delete the folder `%LOCALAPPDATA%\outside_guard`. For the hook, remove the hook block from `.claude/settings.json`, then delete `.claude/hooks/outside_guard` (`outside_guard.exe` on Windows), `.claude/outside_guard_permit.json` and `.claude/outside_guard/`. Nothing else is left behind.

## What it cannot stop (stated plainly)
It is a fence that decides by reading the command text; it does not understand everything the shell does and does not cover every way of writing a command. These forms are not stopped (`--selftest` reports some of these limits as `GAP`).

In short: commands whose writes are hidden inside another program, paths it cannot resolve from the text, and a few option spellings pass; some read-only forms and Windows-style paths are blocked. In full:

- A failed `cd`: the hook assumes every `cd` succeeds. If the target folder does not exist the shell stays where it was, so a relative write that follows (after `;`) lands there. One case is covered: when the command starts outside the project and its first `cd` leaves that place, a relative write after it is judged both at the new folder and at the starting place (so `cd /project && touch f` from an outside folder is blocked even though `&&` would stop it; run it from inside the project). A command that starts inside the project, or a failed `cd` in the middle of a chain of `cd`s, is not covered: run `cd` and the write with `&&`, and make sure the folder exists
- Log permissions: on macOS an ACL can let other users read the log even though the mode is 0600, and the log may hold command text. Keep `.claude/outside_guard/` on a folder only you can read (the Python version has the same limit). Treat mode 0600 as a convenience, not a guarantee
- `find -files0-from FILE` with `-delete` / `-exec`: the starting folders are read from the list in FILE (NUL-separated) when it is a readable regular file at the time the hook runs, and each one is checked. A list that cannot be read then (it is created by an earlier part of the same command, it does not exist, or it is `-` for standard input) is blocked, because the starting folders are unknown
- Opaque forms: `python3 -c` / heredoc python, `npm test` / `pytest` / `make` / `./script.sh` / `bash script.sh` (what they write is not visible), `$(…)` paths, `cd "$X"` with a variable of unknown value, `pip/npm install --target/--prefix`, `chmod/chown`, `open`, `sed` `w`, `perl -pi`, redirects inside `awk`, `truncate`/`shred`, `curl … | bash`, `ssh`/`scp`, `cd -` and `$OLDPWD`, `dd of=~/…` (a tilde output path), `docker run -v` mounts and `docker -H h cp …` (options before `cp`). `xargs` is checked only for arguments visible on the command line, not those coming from stdin
- `rsync --remove-source-files` with a remote source (`host:path`): the source is on another machine, so it is not checked (like `ssh`/`scp`). Local sources are checked
- Wildcards and deep nesting: `*` / `?` in a path are judged as written, not file by file after expansion, so a pattern inside the project that matches a symlink pointing outside (e.g. `rm -rf lin*/x`) passes. command strings re-read from `bash -c` / `eval` are looked into up to 4 levels deep; anything nested deeper is not inspected (`find -exec` and `xargs` do not count toward this limit and are followed further)
- Links inside the destination folder: for `cp a d` (or `cp -t d a`) where `d` is an existing folder, the hook also checks `d/a`, the file `cp` really writes, so a `d/a` that is a symlink pointing outside is blocked. Only `cp`, only plain source names (no `*` `?` `[`), and only that one level: files deeper inside a copied folder are not checked. `mv`, `install` and `rsync` normally replace a link instead of writing through it, so they are not checked this way
- `--target-directory` for `cp` / `mv` / `ln` / `install` (GNU-style options; this is about what the hook reads, not which options your system's commands accept): `--target-directory=<outside>` and `--target-directory <outside>` (also abbreviated `--target=` and `-t<outside>`) are blocked when the outside path is not allowed (always-allowed places such as `/tmp`, listed above, still pass). If the destination comes from `$(…)` or a variable whose value is unknown (`--target-directory="$DEST"`), it is allowed. The `~` in `--target-directory=~/x` is expanded to your home by some shell settings (e.g. zsh `MAGIC_EQUAL_SUBST`), so it is treated as home and blocked. With settings that do not expand it, copying into a folder literally named `~` inside the project is also blocked (over-blocking)
- Over-blocking and slipping through: some read-only forms (`find -exec sort`, `zip -sf`, `git -C <outside> diff -O <file>`, …) are **blocked** (it errs on the side of blocking). A `cd` inside a pipe or `&` also blocks later relative writes inside the project. Conversely, these are not recognised and **pass**: `command --`, `env -C`, the `GIT_DIR` / `GIT_WORK_TREE` environment variables, and alternative option spellings (`tar -fa.tar`, `sort --output <file>` with a space; `--output=<file>` is blocked)
- Empty variables: only forms that clearly become `/` when empty (`rm -rf "$X/"`, `$X/` after `unset X`) are blocked. Single-variable forms such as `rm "$f"`, `rm -rf "$DIR"/*`, `mv a "$DEST"`, `find "$DIR" -delete` are common, so when the variable's value cannot be resolved they are **allowed and only logged** (an accident from an empty variable there is not prevented). When the value is known in the same command (`f=~/x; rm "$f"`), it is blocked
- Variable assignments are not fully tracked: one-shot `FOO=1 cmd` assignments, the order of several assignments on one line, `for` loop variables and a `PATH=… cmd` prefix are mishandled, so it may over-block (`for d in a b; do rm -rf "$d/"; done`) or let a write through (`PATH=… cmd` writing outside)
- **The allow list and the hook itself live inside the project**, so the agent can edit them. We recommend adding permission deny rules for Edit/Write on those two files in `.claude/settings.json` (check the syntax in Claude Code's permissions docs). Bash redirects can still reach them
- Windows-style paths (`C:\…`, `C:/…`, `\\?\…`, `\\server\…`) are **blocked** because inside/outside cannot be decided; **installed as-is on Windows, it also blocks writes inside the project** (when they use Windows-style paths). A Windows binary is built, but supported platforms are macOS and Linux (under WSL it runs as Linux; use the Linux binary there); `--selftest` is not available in the Windows binary; junctions and 8.3 short names pointing from inside the project to outside on native Windows are out of scope
- It is not a complete defence. It is a fence against mistakes, not a security boundary against a hostile agent

## How this was checked
- On macOS and Linux, `cargo test` and `outside_guard --selftest` run the same 519 items, all moved over from the earlier Python version of this tool
- The Rust binary was compared with that Python version (3.10.7) on the same inputs: every self-test input, plus randomly generated and mutated commands, file paths, allow lists and broken JSON (8,341 inputs in total: 2,341 taken from the self-test items and 6,000 generated and mutated with random seed 41, of which 3,136 were blocked; last run 2026-12-15 on the build in this repository). Exit code, standard error text and the log file written were identical, except for the differences listed next and one input class: a lone surrogate escape such as `"\ud800"` in a path (the Python version logs a `UnicodeEncodeError` crash for it; the Rust version has no such error and treats the character as U+FFFD)
- Differences from the Python version, on purpose or by limit:
  - `find -delete` / `-exec` with no starting folder (GNU find then starts at the current folder) is judged by the current folder, and the leading options `-H -L -P -D <flags> -O<n>` are skipped before looking for the starting folder; the Python version checked neither
  - `sed` in-place editing is recognised in bundled short options (`-Ei`, `-ni`, `-i.bak`, `-ie`), in the abbreviated `--in…` form, and the script is found when given as `-e`, `-f`, `--expression=…` or `--file=…`; the Python version missed some of these
  - in the allow list, only `~` and `~/…` are expanded; `~name/…` is an unreadable entry and is skipped (the Python version glued the name onto your home folder)
  - a newly created log file is mode 0600, and an existing log with wider permissions is tightened to 0600 before it is written to (nothing is written if that fails); the Python version used the default mode
  - the hard-link and type checks on the log are made on the file that was actually opened; a log or allow-list path that is a named pipe or other non-regular file is not opened (the Python version would wait on it)
  - `sed -l` does not swallow a following `-i` (on macOS `-l` takes no value), and `sed -I` (macOS in-place) is recognised; in the macOS binary, `sed -i '' …` (the empty backup suffix macOS requires) is read as a suffix, so the script after it is not mistaken for a file
  - a `..` after a symbolic link (`mkdir link/../x`, `tar -C link -C ..`, a relative path in a `Write`) is applied after the link is resolved, as the operating system does; the Python version folded the `..` first. The shell's own `cd link/..` still follows the logical path, as the shell does
  - a log file name that is a symlink is not followed, even when it points inside the project (the Python version appended to the target; this version also opens the log without following links on macOS and Linux)
  - `cp a d` into an existing folder also checks `d/a`; `find -files0-from` lists are read (see the limits above); a relative write after a `cd` that left an outside starting place is also judged at that place
  - if neither `HOME` nor the user database gives a home folder, the program stops with an error (exit code 1); the Python version carried on with the literal `~`
  - when the file path, the command or `cwd` already contains one of the 128 reserved characters (U+10FF80 to U+10FFFF), the call is let through and logged as `allowed (undecidable)`; the same characters in the text being written (`content`, `old_string`, …) are ignored and the write target is still judged
  - if the program cannot find where its own file is, it stops with an error (exit code 1) instead of guessing a project folder
  - file names and link targets that are not valid UTF-8 are followed byte for byte (the 128 characters U+10FF80 to U+10FFFF are reserved inside the program for this, so a real such character in a path is read as a raw byte); standard input that is not valid UTF-8 and a missing `--check` argument end with exit code 1 and a short message (the Python version prints a traceback)
  - the `--selftest` temporary folder is created owner-only in an absolute `TMPDIR`/`TEMP`/`TMP` or else `/tmp`, and the test stops with an error if it cannot create one
- The comparison and timing scripts are not part of this repository, so these counts and times are the maintainer's own measurements and cannot be re-run from here
- Speed: one hook call (process start to exit, a command that gets blocked) took a median of 12 to 25 ms for the Rust binary and 59 to 76 ms for the Python version (300 runs each, two rounds, macOS 27 on Apple silicon, Python 3.10.7, other work running on the machine). Your numbers will differ

## Questions and fix requests
Issues are read, but there is no promise to fix them. The same goes for PRs. Feel free to fork.

## License
MIT — see `LICENSE`.
