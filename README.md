# outside_guard — keep Claude Code inside your project

[日本語](README.ja.md)

A Claude Code hook that stops the agent from creating, changing or deleting files outside your project, right before the command runs.

![demo](assets/demo.gif)

The screen above is real output from running the hook with `--check` (paths are examples).

## Why
Claude Code works in your project folder, but a single command such as `rm -rf ~/Documents/old` or `mkdir ../x` can reach files outside it. `outside_guard` reads each Write / Edit / Bash call before it runs and blocks the ones that would write outside the project. The agent gets a short reason back and can redo the work inside the project or ask you first.

- One Python file, standard library only (Python 3.7 or later; tested on 3.10 and 3.11). No network
- macOS and Linux (WSL runs as Linux). See [What it cannot stop](#what-it-cannot-stop-stated-plainly) for Windows
- A fence against mistakes, not a security boundary. The limits are listed in full below

## Quick start
1. Copy `outside_guard.py` and the tests `outside_guard_selftest.py` into `<project>/.claude/hooks/` (step 3 needs both; the hook itself runs with `outside_guard.py` alone)
2. Add the PreToolUse hook from [Install](#install) to `.claude/settings.json`
3. Run `python3 .claude/hooks/outside_guard.py --selftest`

To try one command without Claude: `python3 .claude/hooks/outside_guard.py --check "mkdir ~/x"` (exit code 2 = blocked).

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
- Writes only `.claude/outside_guard/blocked.jsonl` (a log of blocked calls, plus calls it could not judge and its own internal errors, which are allowed through). `--selftest` creates its test data in a temporary folder (a `__pycache__` may appear in `.claude/hooks/`). No network. Nothing else is modified
- The log is written only when its location is writable and stays inside the project (if `.claude/outside_guard/` or the log file is a symlink pointing outside, or the log file has hard links, nothing is logged). If it cannot be written, the block / allow decision is the same
- The log may contain paths and command text as typed. Do not commit `.claude/outside_guard/`; adding the line `.claude/outside_guard/` to `.gitignore` is the easy way
- If it cannot decide, or the hook itself crashes, it lets the call through and logs it as `allowed (undecidable)` / `crashed (allowed)` (so a broken hook never stops your work). What gets logged is input it could not read, such as a variable whose value is unknown, an unclosed quote, or a Write / Edit call with no file path. Forms it never looks into (`python3 -c`, `npm test`) leave no log

## Install
1. Put the hook, `outside_guard.py`, in `<project>/.claude/hooks/` (the project root is two levels above `.claude/hooks/`). The test file `outside_guard_selftest.py` is optional, but step 3's `--selftest` needs it: put it in the same folder to run it (without it, `--selftest` fails with `ModuleNotFoundError`).
2. Add this to `.claude/settings.json`:
```json
{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Write|Edit|MultiEdit|NotebookEdit|Bash",
        "hooks": [
          { "type": "command", "command": "python3 \"$CLAUDE_PROJECT_DIR/.claude/hooks/outside_guard.py\"", "timeout": 10 }
        ]
      }
    ]
  }
}
```
3. Check it works:
```
python3 .claude/hooks/outside_guard.py --selftest
```

Or, `python3 outside_guard_selftest.py` in the same folder runs the same tests. With the hook file alone, check it with `python3 .claude/hooks/outside_guard.py --check "mkdir ~/x"` (exit code 2 = blocked).

`--check "mkdir ~/x"` tests a single command. It also writes to the log when it blocks or cannot decide; ordinary allowed calls are not logged.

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

`expires` is local time without a time zone, read by Python's `datetime.fromisoformat` (write `YYYY-MM-DDTHH:MM:SS`; a space instead of `T` also works, and a date alone such as `2026-01-01` means 00:00 at the start of that day, not its end; an entry with a time zone such as `Z` or `+09:00` is treated as invalid).

The allow list cannot be overridden by environment variables (the path in `TMPDIR` at start-up and everything under it are allowed; there is no other override by design).

## Uninstall
Remove the hook block from `.claude/settings.json`, then delete `.claude/hooks/outside_guard.py`, `.claude/hooks/outside_guard_selftest.py`, `.claude/hooks/__pycache__/outside_guard*.pyc` (the whole `__pycache__` folder only if no other hook uses it), `.claude/outside_guard_permit.json` and `.claude/outside_guard/`. Nothing else is left behind.

## What it cannot stop (stated plainly)
It is a fence that decides by reading the command text; it does not understand everything the shell does and does not cover every way of writing a command. These forms are not stopped (`--selftest` reports some of these limits as `GAP`).

In short: commands whose writes are hidden inside another program, paths it cannot resolve from the text, and a few option spellings pass; some read-only forms and Windows-style paths are blocked. In full:

- Opaque forms: `python3 -c` / heredoc python, `npm test` / `pytest` / `make` / `./script.sh` / `bash script.sh` (what they write is not visible), `$(…)` paths, `cd "$X"` with a variable of unknown value, `pip/npm install --target/--prefix`, `chmod/chown`, `open`, `sed` `w`, `perl -pi`, redirects inside `awk`, `truncate`/`shred`, `curl … | bash`, `ssh`/`scp`, `cd -` and `$OLDPWD`, `dd of=~/…` (a tilde output path), `docker run -v` mounts and `docker -H h cp …` (options before `cp`). `xargs` is checked only for arguments visible on the command line, not those coming from stdin
- `rsync --remove-source-files` with a remote source (`host:path`): the source is on another machine, so it is not checked (like `ssh`/`scp`). Local sources are checked
- Wildcards and deep nesting: `*` / `?` in a path are judged as written, not file by file after expansion, so a pattern inside the project that matches a symlink pointing outside (e.g. `rm -rf lin*/x`) passes. command strings re-read from `bash -c` / `eval` are looked into up to 4 levels deep; anything nested deeper is not inspected (`find -exec` and `xargs` do not count toward this limit and are followed further)
- `..` after a symbolic link: paths are normalised before links are resolved, so a `..` that follows a symlink inside the project (e.g. `mkdir link/../x`, `tar -C link -C ..`) can be judged against a different place than the one actually written
- Links inside the destination folder: for `cp a d` where `d/a` is a symlink pointing outside, the hook only checks `d`, so it is allowed and the link target outside is overwritten. The contents of the destination folder are not inspected
- `--target-directory` for `cp` / `mv` / `ln` / `install` (GNU-style options; this is about what the hook reads, not which options your system's commands accept): `--target-directory=<outside>` and `--target-directory <outside>` (also abbreviated `--target=` and `-t<outside>`) are blocked when the outside path is not allowed (always-allowed places such as `/tmp`, listed above, still pass). If the destination comes from `$(…)` or a variable whose value is unknown (`--target-directory="$DEST"`), it is allowed. The `~` in `--target-directory=~/x` is expanded to your home by some shell settings (e.g. zsh `MAGIC_EQUAL_SUBST`), so it is treated as home and blocked. With settings that do not expand it, copying into a folder literally named `~` inside the project is also blocked (over-blocking)
- Over-blocking and slipping through: some read-only forms (`find -exec sort`, `zip -sf`, `git -C <outside> diff -O <file>`, …) are **blocked** (it errs on the side of blocking). A `cd` inside a pipe or `&` also blocks later relative writes inside the project. Conversely, these are not recognised and **pass**: `command --`, `env -C`, the `GIT_DIR` / `GIT_WORK_TREE` environment variables, and alternative option spellings (`tar -fa.tar`, `sort --output <file>` with a space; `--output=<file>` is blocked)
- Empty variables: only forms that clearly become `/` when empty (`rm -rf "$X/"`, `$X/` after `unset X`) are blocked. Single-variable forms such as `rm "$f"`, `rm -rf "$DIR"/*`, `mv a "$DEST"`, `find "$DIR" -delete` are common, so when the variable's value cannot be resolved they are **allowed and only logged** (an accident from an empty variable there is not prevented). When the value is known in the same command (`f=~/x; rm "$f"`), it is blocked
- Variable assignments are not fully tracked: one-shot `FOO=1 cmd` assignments, the order of several assignments on one line, `for` loop variables and a `PATH=… cmd` prefix are mishandled, so it may over-block (`for d in a b; do rm -rf "$d/"; done`) or let a write through (`PATH=… cmd` writing outside)
- **The allow list and the hook itself live inside the project**, so the agent can edit them. We recommend adding permission deny rules for Edit/Write on those two files in `.claude/settings.json` (check the syntax in Claude Code's permissions docs). Bash redirects can still reach them
- Windows-style paths (`C:\…`, `C:/…`, `\\?\…`, `\\server\…`) are **blocked** because inside/outside cannot be decided; **installed as-is on Windows, it also blocks writes inside the project** (when they use Windows-style paths). Supported platforms are macOS and Linux (under WSL it runs as Linux); junctions and 8.3 short names pointing from inside the project to outside on native Windows are out of scope
- It is not a complete defence. It is a fence against mistakes, not a security boundary against a hostile agent

## Questions and fix requests
Issues are read, but there is no promise to fix them. The same goes for PRs. Feel free to fork.

## License
MIT — see `LICENSE`.
