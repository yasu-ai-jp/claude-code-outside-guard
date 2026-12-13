#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""outside_guard: Claude Code の PreToolUse フック。プロジェクトの外にファイルやフォルダを作る・書く・移す・消すのを、実行の直前に止める。
A Claude Code PreToolUse hook: blocks creating / writing / moving / deleting files outside the project folder.

目次 / Map: ALLOW(許す場所) / make_ctx / lex・segments(コマンドの文の分け方) / targets_of(操作の先の道) / permitted(許可の一覧) / decide / main
使い方 / Usage:
  フックの入口: 標準入力に JSON(tool_name・tool_input・cwd)。止める時は理由を標準エラーに書いて exit 2、通す時は exit 0。
  python3 outside_guard.py --check "<command>" [--cwd DIR]   # このコマンドを止めるか / would this command be blocked?
  python3 outside_guard.py --selftest                       # 試験 / self test

場所 / Layout: このファイルは <project>/.claude/hooks/outside_guard.py に置く。<project> がプロジェクト(2つ上)。
  許可の一覧 / allow list: <project>/.claude/outside_guard_permit.json  型 / shape:
    {"allow": [{"path": "/abs/or/~/path", "approval": "owner's own words", "date": "YYYY-MM-DD", "expires": "YYYY-MM-DDTHH:MM:SS"}]}
    ・path は絶対パスか ~ 始まり(その下を通す)。ホームそのもの・/・広すぎる道は無効。approval が空なら無効。expires は省略可(省略すると date のその日の終わり)。
    ・許可の一覧は環境変数で上書きできない(起動時の TMPDIR は一時の場所として許可される)。
  止めた記録 / log: <project>/.claude/outside_guard/blocked.jsonl。フックが落ちた時・入力が読めない時は止めずに通し、同じ記録に残す。
許す場所 / Always allowed: プロジェクト・~/.claude・/dev・/tmp・/private/tmp・/private/var/folders・$TMPDIR。
止める操作 / Blocked: Write・Edit・MultiEdit・NotebookEdit の先。Bash の mkdir touch cp mv ditto rsync ln tee install rm rmdir unlink dd(of=) sed -i find(-delete と -exec)
  curl(-o -O) wget(-O -P) git(clone・init・-C 外の書き込み系) tar(x) unzip、リダイレクト(> >> >| &>)の先。bash -c・eval・find -exec・xargs の中身も同じ物差しで見る。
限界 / Limits(止められない形): python -c や heredoc の中の書き込み・スクリプトの中身・npm test や make などが内部で作る場所・$(…) が作る道・
  pip/npm install の行き先・chmod/chown・open・cd の行き先が未知の変数。Windows の絶対パス形は判定できないので止める。--selftest が GAP として一覧を出す。
  許可の一覧もこのファイルもプロジェクトの中にあるので、書き換えられる者がいれば迂回できる(README 参照)。
"""
import datetime, glob, json, os, re, sys
from pathlib import Path

LOG_REL = ".claude/outside_guard/blocked.jsonl"
PERMIT_REL = ".claude/outside_guard_permit.json"
EXTRA_HOME_ALLOW = []   # 足したい場所(ホームからの相対。例: "/.my_backup")
EXTRA_HOME_GLOB = []    # 足したい場所(glob)

def make_ctx(home=None, work=None, tmp_roots=None, env=None, now=None):
    home = os.path.realpath(home or os.path.expanduser("~"))
    work = os.path.realpath(work or Path(__file__).resolve().parent.parent.parent)
    env = os.environ if env is None else env
    tmp = tmp_roots if tmp_roots is not None else ["/tmp", "/private/tmp", "/private/var/folders"] + ([env["TMPDIR"]] if env.get("TMPDIR") else [])
    allow = [work, home + "/.claude", "/dev"] + [os.path.realpath(t) for t in tmp]
    allow += [home + x for x in EXTRA_HOME_ALLOW] + [os.path.realpath(p) for g in EXTRA_HOME_GLOB for p in glob.glob(home + g)]
    return {"home": home, "work": work, "allow": [os.path.realpath(a) for a in allow], "env": dict(env), "now": now or datetime.datetime.now(),
            "permit": work + "/" + PERMIT_REL, "log": work + "/" + LOG_REL}

def under(p, root): return p == root or p.startswith(root.rstrip("/") + "/")

# ---------- コマンドの文の分け方 ----------
OPS = ["&>>", "<<<", ">>", "&>", "&&", "||", ";;", "|&", ">|", ">&", "<&", "<<", "<", ">", ";", "|", "&", "(", ")"]

def strip_heredocs(s):
    out = []; end = []
    for ln in s.split("\n"):
        if end:
            if ln.strip() == end[0]: end.pop(0)
            continue
        out.append(ln)
        for m in re.finditer(r"(?<!<)<<-?\s*(['\"]?)(\w+)\1", ln): end.append(m.group(2))
    return "\n".join(out)

def lex(s):
    """[(種類, 値, チルダ可)]。種類は word か op。引用符の中の > ; は演算子にしない。"""
    toks = []; i = 0; n = len(s); w = []; has = False; tilde = False
    def flush():
        nonlocal w, has, tilde
        if has: toks.append(("word", "".join(w), tilde))
        w = []; has = False; tilde = False
    while i < n:
        c = s[i]
        if c == "\\":
            if i + 1 < n:
                if s[i + 1] != "\n": w.append("\x00" if s[i + 1] == "$" else s[i + 1]); has = True
                i += 2; continue
            i += 1; continue
        if c == "'":
            j = s.find("'", i + 1)
            if j < 0: raise ValueError("閉じていない '")
            w.append(s[i + 1:j].replace("$", "\x00")); has = True; i = j + 1; continue
        if c == '"':
            j = i + 1; buf = []
            while j < n and s[j] != '"':
                if s[j] == "\\" and j + 1 < n and s[j + 1] in '"\\$`': buf.append("\x00" if s[j + 1] == "$" else s[j + 1]); j += 2; continue
                buf.append(s[j]); j += 1
            if j >= n: raise ValueError('閉じていない "')
            w.append("".join(buf)); has = True; i = j + 1; continue
        if c in " \t": flush(); i += 1; continue
        if c == "\n": flush(); toks.append(("op", "\n", False)); i += 1; continue
        if c == "#" and not has:
            while i < n and s[i] != "\n": i += 1
            continue
        if c == "`": flush(); toks.append(("op", ";", False)); i += 1; continue
        op = next((o for o in OPS if s.startswith(o, i)), None)
        if op:
            if has and "".join(w).isdigit() and op[0] in "<>": w = []; has = False   # 2>file の 2
            else: flush()
            toks.append(("op", op, False)); i += len(op); continue
        if not has and c == "~": tilde = True
        w.append(c); has = True; i += 1
    flush()
    return toks

CTRL = {"&&", "||", ";", ";;", "|", "|&", "&", "(", ")", "\n"}
REDIR_W = {">", ">>", ">|", "&>", "&>>"}; REDIR_R = {"<", "<<", "<<<", "<&"}

def segments(toks):
    """[(words[(値,チルダ可)], redirects[(値,チルダ可)])]。リダイレクトの先は words から外す。"""
    segs = []; words = []; reds = []; i = 0
    while i < len(toks):
        k, v, t = toks[i]
        if k == "op" and v in CTRL:
            if words or reds: segs.append((words, reds))
            words = []; reds = []
            if v in ("(", ")"): segs.append(([("\x02" + v, False)], []))   # サブシェルの出入り(中で cd しても外へ戻さない)
        elif k == "op" and (v in REDIR_W or v == ">&"):
            if i + 1 < len(toks) and toks[i + 1][0] == "word":
                nv = toks[i + 1][1]
                if not (v == ">&" and (nv.isdigit() or nv == "-")): reds.append((nv, toks[i + 1][2]))
                i += 1
        elif k == "op" and v in REDIR_R:
            if i + 1 < len(toks) and toks[i + 1][0] == "word": i += 1
        elif k == "word": words.append((v, t))
        i += 1
    if words or reds: segs.append((words, reds))
    return segs

# ---------- 展開 ----------
class Unknown(Exception): pass

def expand(val, tilde, ctx, vars_):
    v = val
    if tilde and (v == "~" or v.startswith("~/")): v = ctx["home"] + v[1:]
    elif tilde and v.startswith("~"): raise Unknown(v)
    def rep(m):
        name = m.group(1) or m.group(2)
        if name == "HOME": return ctx["home"]
        if name in vars_: return vars_[name]
        if name in ("TMPDIR",) and ctx["env"].get("TMPDIR"): return ctx["env"]["TMPDIR"]
        raise Unknown(m.group(0))
    v = re.sub(r"\$(\w+)|\$\{(\w+)\}", rep, v)
    if re.search(r"\$[\d?$!@*#-]|\$\(|\$\{|\$$", v): raise Unknown(v)
    return v.replace("\x00", "$")

def operands(args, with_arg=()):
    """オプションを除いた引数の一覧と、オプションが取った値の一覧。"""
    ops = []; vals = []; skip = False; dd = False
    for a in args:
        if skip: vals.append(a); skip = False; continue
        if dd or not a.startswith("-") or a == "-": ops.append(a); continue
        if a == "--": dd = True; continue
        if a in with_arg: skip = True
        elif "=" in a and a.split("=")[0] in with_arg: vals.append(a.split("=", 1)[1])
    return ops, vals

SKIP_PREFIX = {"then", "do", "else", "elif", "if", "while", "until", "!", "{", "}", "time", "command", "builtin", "nohup", "exec", "sudo", "env", "export", "local", "declare", "typeset", "readonly",
               "nice", "timeout", "ionice", "stdbuf", "setsid", "caffeinate"}
# 前に付ける物が取る値つきオプション(その値も一緒に飛ばす)。timeout は続けて「時間」も1つ飛ばす
PREFIX_ARG = {"sudo": {"-u", "-g", "-h", "-p", "-C", "-r", "-t", "-D", "-R", "-T", "-U"}, "nice": {"-n"}, "ionice": {"-c", "-n", "-p"}, "env": {"-u", "-C", "-S"},
              "timeout": {"-s", "-k", "--signal", "--kill-after"}, "stdbuf": {"-i", "-o", "-e"}, "caffeinate": {"-t", "-w"}, "time": set()}
READONLY_CMDS = {"ls", "cat", "grep", "egrep", "fgrep", "stat", "head", "tail", "wc", "file", "du", "df", "echo", "printf", "test", "[", "basename", "dirname", "diff", "cmp", "md5", "md5sum", "shasum", "sha256sum", "readlink", "realpath", "pwd", "true", "false"}

SHELLS = {"bash", "sh", "zsh", "dash", "ksh"}
XARGS_ARG = {"-I", "-n", "-P", "-L", "-s", "-E", "-d", "-a", "--max-args", "--max-procs", "--max-lines", "--delimiter", "--arg-file", "--replace"}

# git は「通す物の一覧」で決める:一覧に当たった読むだけの形だけ通し、それ以外は(一覧に無い物も)作業の場所(-C か cwd)を書き込み先として見る。
FIND_VAL = {"-name", "-iname", "-path", "-ipath", "-wholename", "-iwholename", "-regex", "-iregex", "-lname", "-ilname", "-newer", "-samefile", "-user", "-group", "-perm", "-type", "-size", "-mtime", "-mmin"}   # 値を1つ取る find の条件
GIT_READ_CMDS = {"check-attr", "check-ignore", "status", "log", "diff", "show", "rev-parse", "rev-list", "describe", "blame", "shortlog", "ls-files", "ls-tree", "ls-remote", "cat-file", "grep", "show-ref", "for-each-ref", "name-rev",
                 "merge-base", "count-objects", "check-ignore", "var", "version", "help", "diff-tree", "diff-files", "diff-index", "show-branch", "verify-commit", "verify-tag", "whatchanged"}
GIT_READ_BAD = ("--output", "-O", "--open-files-in-pager")   # 読むだけの顔をして、ファイルを書く・外の物を動かすオプション
GIT_CFG_OK = {"--get", "--get-all", "--get-regexp", "--get-urlmatch", "--get-color", "--get-colorbool", "--list", "--show-origin", "--show-scope", "--global", "--system", "--local", "--worktree",
              "--file", "--blob", "--includes", "--no-includes", "--name-only", "--null", "--type", "--bool", "--int", "--bool-or-int", "--path", "--expiry-date", "--default", "--fixed-value"}
GIT_CFG_VAL = {"-f", "--file", "--blob", "--type", "--default"}   # 値を別の引数で取るオプション
GIT_BR_LONG = {"--list", "--all", "--remotes", "--verbose", "--show-current", "--contains", "--no-contains", "--merged", "--no-merged", "--points-at", "--sort", "--format", "--column",
               "--no-column", "--abbrev", "--no-abbrev", "--ignore-case", "--color", "--no-color", "--omit-empty"}
GIT_TAG_LONG = (GIT_BR_LONG - {"--all", "--remotes", "--verbose", "--show-current", "--abbrev", "--no-abbrev", "--color", "--no-color", "--omit-empty"}) | {"--verify"}
GIT_LIST_MODE = {"--list", "--contains", "--no-contains", "--merged", "--no-merged", "--points-at", "--verify"}
GIT_VAL_REQ = {"--sort", "--format", "--column"}   # 値が別の引数で続く(値が - で始まっても値: --sort -committerdate)

def git_readonly(subcmd, rest):
    """git の読むだけの形か。一覧に当たった物だけ True。迷ったら False(止める側)。"""
    if subcmd in GIT_READ_CMDS: return not any(a.startswith(GIT_READ_BAD) for a in rest)
    if subcmd == "config":
        r = []; i = 0
        while i < len(rest):
            if rest[i] in GIT_CFG_VAL: i += 2; continue
            r.append(rest[i]); i += 1
        longs = {a.split("=", 1)[0] for a in r if a.startswith("--")}
        shorts = "".join(a[1:] for a in r if a.startswith("-") and not a.startswith("--"))
        if not longs <= GIT_CFG_OK or set(shorts) - set("lzf") or any(a.startswith("-f") and len(a) > 2 for a in rest if not a.startswith("--")): return False
        if longs & {"--get", "--get-all", "--get-regexp", "--get-urlmatch", "--get-color", "--get-colorbool", "--list"} or "l" in shorts: return True
        pos = [a for a in r if not a.startswith("-")]
        if pos[:1] in (["get"], ["list"]): return True
        return len(pos) <= 1 and pos[:1] not in (["set"], ["unset"], ["edit"])   # config <key>(値なし)は読み取り。config <key> <値> は書き込み
    if subcmd in ("branch", "tag"):
        r = []; i = 0
        while i < len(rest):
            if rest[i] in GIT_VAL_REQ: i += 2; continue
            r.append(rest[i]); i += 1
        longs = {a.split("=", 1)[0] for a in r if a.startswith("--")}
        shorts = "".join(re.sub(r"\d", "", a[1:]) for a in r if a.startswith("-") and not a.startswith("--") and a != "-")
        okl, oks = (GIT_BR_LONG, set("lavri")) if subcmd == "branch" else (GIT_TAG_LONG, set("lniv"))
        if not longs <= okl or not set(shorts) <= oks: return False
        listmode = bool(longs & GIT_LIST_MODE) or "l" in shorts or (subcmd == "tag" and "v" in shorts)
        return listmode or not [x for x in r if not x.startswith("-")]
    if subcmd == "remote": return not rest or rest[0] in ("show", "get-url") or all(a in ("-v", "--verbose") for a in rest)
    if subcmd == "reflog": return not rest or rest[0] == "show"
    if subcmd == "symbolic-ref": return len([a for a in rest if not a.startswith("-")]) == 1 and all(a in ("-q", "--quiet", "--short") or not a.startswith("-") for a in rest)
    if subcmd == "stash": return rest[:1] in (["list"], ["show"])
    if subcmd == "worktree": return rest[:1] == ["list"]
    if subcmd == "submodule": return rest[:1] in (["status"], ["summary"])
    return False

def tar_info(args):
    """(モードの集合 {x,c,r,u,O(標準出力へ出すだけ)}, 書き出す先の書庫 or None, -C の先の一覧)。-C は何回出ても全部返す。-czf FILE / czf FILE / --file=FILE を読む。"""
    modes = set(); archive = None; ds = []; i = 0
    if args and not args[0].startswith("-"):   # 昔の書き方 tar czf FILE …
        cl = args[0]; modes = set(c for c in cl if c in "xcruO"); i = 1
        if "f" in cl and len(args) > 1: archive = args[1]; i = 2
    while i < len(args):
        a = args[i]
        if a in ("-C", "--directory") and i + 1 < len(args): ds.append(args[i + 1]); i += 2; continue
        if a.startswith("--directory="): ds.append(a.split("=", 1)[1])
        elif a.startswith("-C") and len(a) > 2 and not a.startswith("--"): ds.append(a[2:])   # -C../x の直結
        elif a.startswith("--file="): archive = a.split("=", 1)[1]
        elif a in ("--extract", "--get"): modes.add("x")
        elif a == "--to-stdout": modes.add("O")   # 標準出力へ出すだけ(ファイルを作らない)
        elif a == "--create": modes.add("c")
        elif a in ("--append", "--update"): modes.add("r")
        elif a == "--file" and i + 1 < len(args): archive = args[i + 1]; i += 2; continue
        elif a.startswith("-") and not a.startswith("--") and len(a) > 1:
            modes |= set(c for c in a[1:] if c in "xcruO")
            if "f" in a[1:] and i + 1 < len(args): archive = args[i + 1]; i += 2; continue
        i += 1
    return modes, archive, ds

T_VAL_SHORT = {"cp": "S", "mv": "S", "ln": "S", "install": "mogSBfNMT"}   # 値を取る短いオプション(-t 以外)
T_VAL_LONG = ("--suffix", "--mode", "--owner", "--group", "--strip-program")   # 値を必ず取る長い名前(= なしなら次が値)。--backup[=方法] は値が任意なので入れない
# 値を取らない長い名前(略した名前がこれらにも当たるなら、値つきとは読まない。読むと次の -t を飛ばして先が抜ける)
T_NOVAL_LONG = ("--strip", "--strip-trailing-slashes", "--symbolic", "--symbolic-link", "--sparse", "--compare", "--context", "--debug", "--directory", "--no-target-directory",
                "--preserve-timestamps", "--verbose", "--backup", "--no-dereference", "--no-clobber", "--dereference", "--preserve", "--parents", "--recursive", "--force", "--interactive",
                "--link", "--logical", "--physical", "--relative", "--update", "--one-file-system", "--archive", "--attributes-only", "--copy-contents", "--remove-destination",
                "--reflink", "--keep-directory-symlink", "--exchange", "--no-copy", "--no-preserve", "--help", "--version")

def norm_t(args, cmd):
    """cp・mv・ln・install の「先のフォルダ」の書き方を -t 値 の1通りにそろえる。
    --target-directory=値・略した長い名前(--target=値・--t 値 など)・値の直結(-t/x)・短いオプションのまとめ(-at 値・-at/x)。
    値を取るオプション(-S .bak・-m 755・-otom・--suffix x)の値の中の t は -t と読まない。"""
    vs = T_VAL_SHORT.get(cmd, ""); out = []; dd = False; skip = False; tg = []; take = False
    for a in args:
        if take: tg.append(a); out.append(a); take = False; continue
        if skip: out.append("--\x02"); skip = False; continue   # 別のオプションが飲んだ値(接尾辞・権限など)。後の operands で道として読ませない
        if dd or a == "-" or not a.startswith("-"): out.append(a); continue
        if a == "--": dd = True; out.append(a); continue
        if a.startswith("--"):
            name, eq, val = a.partition("=")
            if len(name) >= 3 and "--target-directory".startswith(name):
                if eq: out += ["-t", val]; tg.append(val)
                else: out.append("-t"); take = True
                continue
            if not eq and len(name) >= 3 and (name in T_VAL_LONG or any(l.startswith(name) for l in T_VAL_LONG) and not any(l.startswith(name) for l in T_NOVAL_LONG)): skip = True
            out.append(a); continue
        k = None
        for idx, c in enumerate(a[1:], 1):
            if c == "t": k = idx; break
            if c in vs:   # ここから先はこのオプションの値(無ければ次の引数が値)
                if idx == len(a) - 1: skip = True
                break
        if k is None: out.append(a); continue
        if k > 1: out.append(a[:k])
        out.append("-t")
        if a[k + 1:]: out.append(a[k + 1:]); tg.append(a[k + 1:])
        else: take = True
    return out, tg   # tg: -t の値だけ(先のフォルダ)。別のオプションの値や -- の後の "-t" は入らない

def tilde_t(tg, ctx):
    """--target-directory=~/x の ~ は、zsh の MAGIC_EQUAL_SUBST などシェルの設定でホームに展開される。外として見る(止める側に倒す)。"""
    return [ctx["home"] + x[1:] if x == "~" or x.startswith("~/") else x for x in tg]

def targets_of(words, ctx, vars_, cwd, sub=None):
    """1つの文(単語の列)から [(操作, 先の生の文字列)]。cd と VAR=値 は vars_・cwd[0] を更新する。
    sub(リスト)を渡すと、中身が見える入れ子(bash -c '…'・eval・find -exec …・xargs …)を ("sh", 文字列) / ("words", 単語の列) で足す。"""
    ws = []; lead = True
    for v, t in words:
        try: ws.append(expand(v, t, ctx, vars_))
        except Unknown:
            ws.append("\x01" + v)   # 展開できない単語(判定できない物として扱う)
            m = re.match(r"^([A-Za-z_]\w*)=", v)
            if lead and m: vars_.pop(m.group(1), None)   # 展開できない値を入れ直した変数は、古い値を捨てる(分からない=空かもしれない)
        if not (v in SKIP_PREFIX or re.match(r"^[A-Za-z_]\w*=", v)): lead = False
    off = 0
    def drop():
        nonlocal off
        ws.pop(0); off += 1
    while ws and "\x01" not in ws[0] and (ws[0] in SKIP_PREFIX or re.match(r"^[A-Za-z_]\w*=", ws[0])):
        m = re.match(r"^([A-Za-z_]\w*)=(.*)$", ws[0])
        pre = ws[0]
        if m:
            val = m.group(2)
            if val == "~" or val.startswith("~/"): val = ctx["home"] + val[1:]   # 代入の右辺の ~ はシェルが展開する
            vars_[m.group(1)] = val
        drop()
        if pre in PREFIX_ARG or pre in ("nice", "timeout"):   # 前に付ける物のオプション(sudo -u u / nice -n 5 / timeout 10 …)
            while ws and ws[0].startswith("-") and "\x01" not in ws[0]:
                a = ws[0]; drop()
                if a in PREFIX_ARG.get(pre, ()) and ws: drop()
                elif pre == "nice" and re.match(r"^-\d+$", a): pass
            if pre == "timeout" and ws and re.match(r"^[\d.]+[smhd]?$", ws[0]): drop()
    if not ws or "\x01" in ws[0]: return []
    cmd = os.path.basename(ws[0]); args = ws[1:]; out = []
    if sub is not None:
        for w in ws:   # 二重引用符の中の $(…) も、中身を同じ物差しで見る
            for j in [m.start() for m in re.finditer(r"\$\(", w)]:
                depth = 0
                for k in range(j + 1, len(w)):
                    if w[k] == "(": depth += 1
                    elif w[k] == ")":
                        depth -= 1
                        if depth == 0: sub.append(("sh", w[j + 2:k].replace("\x01", "").replace("\x00", "$"))); break
        if cmd in SHELLS:   # bash -c '文' / bash -lc '文'
            for i, a in enumerate(args[:-1]):
                if re.match(r"^-[A-Za-z]*c[A-Za-z]*$", a): sub.append(("sh", args[i + 1].replace("\x01", "").replace("\x00", "$"))); break
        elif cmd == "eval" and args: sub.append(("sh", " ".join(args).replace("\x01", "").replace("\x00", "$")))
        elif cmd == "find":
            j = 0
            while j < len(ws):
                if ws[j] in ("-exec", "-execdir", "-ok", "-okdir"):
                    k = next((x for x in range(j + 1, len(ws)) if ws[x] in (";", "+")), len(ws))
                    if k > j + 1: sub.append(("words", words[off + j + 1:off + k]))
                    j = k
                j += 1
        elif cmd == "xargs":
            i = 0
            while i < len(args) and args[i].startswith("-") and args[i] != "--":
                i += 2 if args[i] in XARGS_ARG else 1
            if i < len(args) and args[i] == "--": i += 1
            if i < len(args): sub.append(("words", words[off + 1 + i:]))
    if cmd == "git":
        base = ""; i = 0; subcmd = None; gdirs = []
        while i < len(args):
            a = args[i]
            if a == "-C" and i + 1 < len(args): v = args[i + 1]; base = v if v.startswith("/") or not base else base + "/" + v; i += 2; continue
            if a in ("--git-dir", "--work-tree") and i + 1 < len(args): gdirs.append(args[i + 1]); i += 2; continue
            if a.startswith(("--git-dir=", "--work-tree=")): gdirs.append(a.split("=", 1)[1]); i += 1; continue
            if a in ("-c", "--namespace") and i + 1 < len(args): i += 2; continue
            if a.startswith("-"): i += 1; continue
            subcmd = a; break
        rest = args[i + 1:] if subcmd else []
        J = lambda d: (base + "/" + d) if base and not d.startswith("/") else d
        sep = next((rest[k + 1] for k, a in enumerate(rest[:-1]) if a == "--separate-git-dir"), None) or next((a.split("=", 1)[1] for a in rest if a.startswith("--separate-git-dir=")), None)
        ro = (not subcmd) or git_readonly(subcmd, rest)   # 読むだけの一覧に当たらない物は、一覧に無い物も含めて書き込みとして見る
        extra = [("git --git-dir/--work-tree", J(x)) for x in gdirs] if not ro else []
        if sep: extra.append(("git --separate-git-dir", J(sep)))
        if subcmd == "clone":
            o, _ = operands(rest, ("-b", "--branch", "--depth", "-o", "--origin", "-c", "--config", "--reference", "--separate-git-dir", "-j", "--jobs", "--template", "-u", "--upload-pack", "--filter"))
            dest = o[1] if len(o) > 1 else (re.sub(r"\.git$", "", o[0].rstrip("/")).rsplit("/", 1)[-1].rsplit(":", 1)[-1] if o else ".")
            out = [("git clone", J(dest))] + extra
        elif subcmd == "init":
            o, _ = operands(rest, ("--template", "-b", "--initial-branch", "--separate-git-dir")); d = o[0] if o else "."
            out = [("git init", J(d))] + extra
        elif subcmd == "worktree" and rest[:1] == ["add"]:
            o, _ = operands(rest[1:], ("-b", "-B", "--reason")); out = ([("git worktree add", J(o[0]))] if o else []) + extra
            if base: out.append(("git -C worktree", base))
        elif not ro:
            out = extra + [("git -C " + subcmd if base else "git " + subcmd, base or ".")]   # -C の先(無ければ cwd)が書き込み先
            if subcmd == "config":   # 家・システムの設定ファイルや -f の先へ値を書く
                fl = next((rest[k + 1] for k, a in enumerate(rest[:-1]) if a in ("-f", "--file")), None) or next((a.split("=", 1)[1] for a in rest if a.startswith("--file=")), None)
                if "--global" in rest: out.append(("git config --global", ctx["home"] + "/.gitconfig"))
                if "--system" in rest: out.append(("git config --system", "/etc/gitconfig"))
                if fl: out.append(("git config --file", J(fl)))
        # 出力をファイルへ書くオプション(git archive -o・format-patch -o/--output-directory・diff/log/show --output・bundle create の先)。読むだけの判定と別に、その先を見る
        o_opts = ("--output", "--output-directory") + (("-o",) if subcmd in ("archive", "format-patch") else ())
        for k, a in enumerate(rest):
            if a == "--": break
            if a in o_opts and k + 1 < len(rest): out.append(("git " + subcmd + " " + a, J(rest[k + 1])))
            elif a.startswith(("--output=", "--output-directory=")): out.append(("git " + subcmd + " " + a.split("=", 1)[0], J(tilde_t([a.split("=", 1)[1]], ctx)[0])))   # = の後の ~ はシェルの設定でホームになる(止める側)
            elif "-o" in o_opts and a.startswith("-o") and len(a) > 2 and not a.startswith("--"): out.append(("git " + subcmd + " -o", J(a[2:])))
        if subcmd == "bundle" and rest[:1] == ["create"]:
            o, _ = operands(rest[1:], ("--version",)); out += [("git bundle create", J(o[0]))] if o else []
        return [(op, x) for op, x in out if x != "-"]
    if cmd == "tar":
        modes, archive, ds = tar_info(args)
        out = []
        if "x" in modes and "O" not in modes:
            cum = None   # -C は前の -C からの相対で順に解く(GNU tar と同じ1通り)。途中の場所も全部見る
            for d in ds:
                cum = d if cum is None or d.startswith(("/", "~")) else cum.rstrip("/") + "/" + d
                out.append(("tar x", cum))
            if not ds: out.append(("tar x", "."))
        if modes & set("cru") and archive and archive != "-": out.append(("tar c", archive))
        return out
    if cmd in ("docker", "podman"):   # docker cp <コンテナ>:<道> <ホストの道>:行き先がホスト側のときだけ書き込み先になる
        k = [x for x in args if not x.startswith("-")]
        if k[:1] == ["cp"] or k[:2] == ["container", "cp"]:
            o, _ = operands(args[args.index("cp") + 1:])
            isct = lambda x: ":" in x and "/" not in x.split(":", 1)[0] and not x.startswith(".")   # c:/x の形(コンテナ側)
            if len(o) == 2 and isct(o[0]) and not isct(o[1]): return [("docker cp", o[1])] if o[1] != "-" else []
        return []
    if cmd == "zip":
        o, v = operands(args, ("-x", "-i", "-b", "-t", "-tt", "-P", "-n", "-O", "-fz", "-ll", "--output-file"))
        dest = (v[-1] if any(a in ("-O", "--output-file") for a in args) else (o[0] if o else None))
        return [("zip", dest)] if dest and dest != "-" else []
    if cmd == "sort":
        out = [("sort -o", a[2:]) for a in args if a.startswith("-o") and len(a) > 2 and not a.startswith("--")]
        out += [("sort -o", args[i + 1]) for i, a in enumerate(args[:-1]) if a == "-o"] + [("sort -o", a.split("=", 1)[1]) for a in args if a.startswith("--output=")]
        return out
    if cmd == "unset":
        for a in args: vars_[a] = ""   # 空になった変数として扱う
        return []
    if cmd == "unzip":
        if any(re.match(r"^-[A-Za-z]+$", a) and set(a[1:]) & set("lvtpzZ") for a in args): return []   # 一覧・試し・標準出力・コメントの表示(-z)だけ(-qt のようにまとめた形も)
        d = next((args[i + 1] for i, a in enumerate(args[:-1]) if a == "-d"), None)
        return [("unzip", d or ".")]
    if cmd in ("cd", "pushd"):
        o, _ = operands(args)
        if o and "\x01" in o[0]: raise Unknown(o[0].replace("\x01", ""))   # 行き先が未知の変数: 判定できない物として記録に残す
        if not o: cwd[0] = ctx["home"]
        elif o[0] != "-": cwd[0] = os.path.normpath(o[0] if o[0].startswith("/") else cwd[0] + "/" + o[0])
        return []
    if cmd == "mkdir": o, _ = operands(args, ("-m", "--mode")); out = [("mkdir", x) for x in o]
    elif cmd == "touch": o, _ = operands(args, ("-t", "-d", "-r", "-A", "--date", "--reference")); out = [("touch", x) for x in o]
    elif cmd in ("rm", "rmdir", "unlink"): o, _ = operands(args); out = [(cmd, x) for x in o]
    elif cmd == "tee": o, _ = operands(args); out = [("tee", x) for x in o]
    elif cmd == "mv": args, tg = norm_t(args, cmd); tg = tilde_t(tg, ctx); o, v = operands(args, ("-t", "-S", "--suffix", "--target-directory")); out = [("mv", "./-" if x == "-" else x) for x in o + tg]   # 元も先も書き換え。-S の値は先ではない
    elif cmd in ("cp", "install", "ditto", "rsync", "ln"):
        wa = {"cp": ("-t", "--target-directory", "-S", "--suffix"), "install": ("-m", "-o", "-g", "-t", "-S", "-B", "--suffix", "--mode", "--owner", "--group"), "ditto": ("--arch", "--bom"), "ln": ("-t", "--target-directory", "-S", "--suffix"),
              "rsync": ("-e", "--rsh", "--exclude", "--include", "--exclude-from", "--include-from", "-f", "--filter", "--files-from", "--backup-dir", "--log-file", "--partial-dir", "--temp-dir", "-T", "--compare-dest")}[cmd]
        if cmd == "rsync":
            dry = any(a == "--dry-run" or re.match(r"^-[A-Za-z]*n[A-Za-z]*$", a) for a in args)   # 試しに流すだけ(でも --log-file は書く)
            lg = [args[k + 1] for k, a in enumerate(args[:-1]) if a == "--log-file"] + [a.split("=", 1)[1] for a in args if a.startswith("--log-file=")]
            extra_r = [("rsync --log-file", x) for x in lg]
            if "--remove-source-files" in args and not dry:   # コピー元が消える: 元(最後以外の引数。host:道 は見えない)も書き換えの先
                oo, _ = operands(args, wa); extra_r += [("rsync --remove-source-files", x) for x in oo[:-1] if not re.match(r"^[^/]*:", x)]
            if dry: return [(op, x) for op, x in extra_r if x != "-"]
            oo, _ = operands(args, wa); dest = oo[-1] if len(oo) >= 2 and not re.match(r"^[^/]*:", oo[-1]) else None
            for k, a in enumerate(args):   # 作業用・控え・途中のフォルダ(--backup-dir など)も書き込みの先。--opt=~/x の ~ はシェルの設定で展開されうるので外として見る
                for opt in ("--backup-dir", "--partial-dir", "--temp-dir", "-T"):
                    if a == opt and k + 1 < len(args): vals = [args[k + 1]]
                    elif opt.startswith("--") and a.startswith(opt + "="): vals = tilde_t([a.split("=", 1)[1]], ctx)
                    elif opt == "-T" and a.startswith("-T") and len(a) > 2: vals = tilde_t([a[2:]], ctx)   # -Tdir(値の直結)
                    else: vals = []
                    for x in vals:
                        if not x.startswith(("/", "~", "$")) and "\x01" not in x:   # 相対の道:rsync の版と種類で数え方が違う(書き先から/今の場所から)ので、ありうる数え方を全部見る(どれかが外なら止める)
                            bases = {"."} if (opt in ("--temp-dir", "-T") or not dest) else set()   # --temp-dir は版によって今の場所から数える(macOS の rsync で実測)。控え・途中は書き先から
                            if dest:
                                dd_ = dest.rstrip("/") or "/"
                                isdir = dest.endswith("/") or os.path.isdir(dd_ if dd_.startswith("/") else os.path.join(cwd[0], dd_))
                                bases |= {dd_} if isdir else {dd_, os.path.dirname(dd_) or "."}   # 書き先がフォルダと分かれば、そのフォルダから
                            extra_r += [("rsync " + opt, b + "/" + x) for b in sorted(bases)]
                        else: extra_r.append(("rsync " + opt, x))
        else: extra_r = []
        t_opt = False; tg = []; inst_d = False
        if cmd == "install":   # macOS の -M 道(メタデータの記録を書く先)・-d(引数は全部作るフォルダ)
            for k, a in enumerate(args):
                if a == "--": break
                if a.startswith("--"):
                    if len(a) >= 4 and "--directory".startswith(a): inst_d = True
                    continue
                if not a.startswith("-") or a == "-": continue
                for idx, c in enumerate(a[1:], 1):
                    if c == "d": inst_d = True
                    if c == "M":
                        mv_ = a[idx + 1:] or (args[k + 1] if k + 1 < len(args) else "")
                        if mv_: extra_r.append(("install -M", mv_))
                        break
                    if c in "mogSBfNTt": break
        if cmd in ("cp", "install", "ln"): args, tg = norm_t(args, cmd); tg = tilde_t(tg, ctx); t_opt = bool(tg)
        o, v = operands(args, wa)
        if inst_d: out = [(cmd, x) for x in o]
        elif t_opt: out = [(cmd, x) for x in tg]   # -t DIR なら先は DIR(引数は全部元。-m・-S などの値は先ではない)
        elif cmd == "ln" and len(o) == 1: out.append(("ln", "."))
        elif cmd == "rsync" and len(o) == 1: pass   # 元だけの rsync は一覧を出すだけ(書き先が無い)
        elif o: out.append((cmd, o[-1]))
        if cmd in ("cp", "install", "ln"): out = [(op, "./-" if x == "-" else x) for op, x in out]   # この3つの「-」は標準出力ではなく、その名のファイル
        out += extra_r
    elif cmd == "dd": out = [("dd", a[3:]) for a in args if a and a.startswith("of=")]
    elif cmd == "sed":
        ins = any(a == "-i" or a.startswith("-i") and not a.startswith("-in") or a == "--in-place" or a.startswith("--in-place") for a in args if a)
        if ins:
            o, _ = operands(args, ("-e", "-f", "--expression", "--file")); has_script = any(a in ("-e", "-f", "--expression", "--file") for a in args)
            out = [("sed -i", x) for x in (o if has_script else o[1:])]
    elif cmd == "find":
        has_del = False; j = 0
        while j < len(args):   # 式を前から読む:値を取る条件(-name x など)の値は飛ばす。-fprint・-fprint0・-fprintf・-fls は結果をファイルへ書く(読むだけの find でも)
            a = args[j]
            if a in FIND_VAL: j += 2; continue
            if a in ("-fprint", "-fprint0", "-fls") and j + 1 < len(args): out.append(("find " + a, args[j + 1])); j += 2; continue
            if a == "-fprintf" and j + 1 < len(args): out.append(("find " + a, args[j + 1])); j += 3; continue
            if a == "-delete": has_del = True
            j += 1
        inner = []
        for j, a in enumerate(args):
            if a in ("-exec", "-execdir", "-ok", "-okdir") and j + 1 < len(args): inner.append(os.path.basename(args[j + 1]))
        read_only = bool(inner) and not has_del and all(c in READONLY_CMDS for c in inner)   # ls などを呼ぶだけなら、find の起点は書き込みの先ではない
        if not read_only and (has_del or inner):
            for a in args:
                if a.startswith(("-", "(", "!")): break
                out.append(("find -delete/-exec", a))
    elif cmd == "curl":
        args = [x for a in args for x in ([a[:2], a[2:]] if a.startswith("-o") and len(a) > 2 else [a])]   # -o../x の直結
        _, v = operands(args, ("-o", "--output", "--output-dir")); out = [("curl -o", x) for x in v]
        if any(a in ("-O", "--remote-name") for a in args) and not out: out = [("curl -O", ".")]
    elif cmd == "wget":
        args = [x for a in args for x in ([a[:2], a[2:]] if a[:2] in ("-O", "-P") and len(a) > 2 and not a.startswith("--") else [a])]   # -O../x の直結
        _, v = operands(args, ("-O", "-P", "--output-document", "--directory-prefix")); out = [("wget -O", x) for x in v]
        if not out: out = [("wget", ".")]
    return [(op, x) for op, x in out if x != "-"]

def resolve(raw, cwd, ctx, vars_):
    """生の先 → 実パス。判定できなければ None。"""
    p = raw
    if not p.startswith("/"): p = cwd + "/" + p
    return os.path.realpath(os.path.normpath(p))

# ---------- 許可の紙 ----------
def permitted(rp, ctx):
    """(通す?, 期限切れで落ちた物があるか)。許可の紙の『道』の下で、期限内なら通す。"""
    try: d = json.loads(Path(ctx["permit"]).read_text(encoding="utf-8"))
    except (OSError, ValueError): return False, False
    expired = False
    lst = d.get("allow") if isinstance(d, dict) else None
    for e in (lst if isinstance(lst, list) else []):   # 型が壊れた許可の紙は空として扱う(落ちて通すのを防ぐ)
        try:
            if not str(e.get("approval") or "").strip(): continue
            road = str(e.get("path") or "")
            if road.startswith("~"): road = ctx["home"] + road[1:]
            if not road.startswith("/"): continue
            road = os.path.realpath(road)
            if road in ("/", ctx["home"], os.path.dirname(ctx["home"])) or len(road.strip("/").split("/")) < 3: continue   # 広すぎる道は無効
            lim = e.get("expires") or (str(e.get("date")) + "T23:59:59.999999")   # 日付だけなら、その日の終わり(最後の1秒の途中で切れないように)
            alive = datetime.datetime.fromisoformat(lim) >= ctx["now"]
            if under(rp, road):
                if alive: return True, False
                expired = True
        except (ValueError, TypeError, AttributeError): continue
    return False, expired

# ---------- 判定 ----------
WIN_ABS = re.compile(r"^(?:[A-Za-z]:[\\/]|\\\\|//[?.]/)")

def check_path(raw, cwd, ctx, vars_=None):
    """(止める理由 or None)。許す場所か・許可の紙にあるか。"""
    if WIN_ABS.match(raw): return (raw, False)   # Windows 形の絶対パス(C:\… C:/… \\?\… \\server\…)は、この道具では中か外か判定できない=止める側に倒す
    rp = resolve(raw, cwd, ctx, vars_ or {})
    if any(under(rp, a) for a in ctx["allow"]): return None
    ok, expired = permitted(rp, ctx)
    return None if ok else (rp, expired)

DESTRUCTIVE = {"rm", "rmdir", "unlink", "mv", "rsync", "find -delete/-exec"}   # 空の変数で / を巻き込みうる操作だけ(mkdir "$X" などは空だと失敗するだけなので止めない)
EMPTY_VAR = re.compile(r"^\$(\w+|\{\w+\})/+$")   # "$X/" だけの道(X が空だと / になるとはっきりしている形)。"$f"・"$DIR"/* ・ "$DIR" は通して記録だけ

def bash_violations(cmd, cwd0, ctx, vars0=None, depth=0):
    out = []; unknown = []
    try: toks = lex(strip_heredocs(cmd))
    except ValueError: return [], ["unparsable command (unclosed quote) / コマンドの文が読めない(引用符が閉じていない)"]
    cwd = [cwd0 or ctx["work"]]; vars_ = dict(vars0 or {})
    todo = [(w, r) for w, r in segments(toks)]; scopes = []
    while todo:
        words, reds = todo.pop(0)
        if len(words) == 1 and words[0][0] in ("\x02(", "\x02)"):   # サブシェル: 入る時の cd・変数を覚え、出る時に戻す
            if words[0][0] == "\x02(": scopes.append((cwd[0], dict(vars_)))
            elif scopes:
                c0, v0 = scopes.pop(); cwd[0] = c0; vars_.clear(); vars_.update(v0)
            continue
        cwd_before = cwd[0]   # リダイレクトはシェルの順で、cd の前の場所で判定する
        try:
            sub = []
            for op, raw in targets_of(words, ctx, vars_, cwd, sub):
                if "\x01" in raw:
                    bare = raw.replace("\x01", "").replace("\x00", "$")
                    if EMPTY_VAR.match(bare) and op in DESTRUCTIVE: out.append((op, bare, ("(variable may be empty / 空かもしれない: %s)" % bare, False)))
                    elif re.match(r"^~[A-Za-z_]", bare): out.append((op, bare, ("(another user's home / 他のユーザーのホーム: %s)" % bare, False)))
                    else: unknown.append(bare)
                    continue
                r = check_path(raw, cwd[0], ctx, vars_)
                if r: out.append((op, raw, r))
            for kind, payload in sub:   # 中身が見える入れ子は同じ物差しで見る(子のシェルなので cd・変数は外へ戻さない)
                if kind == "sh":
                    if depth >= 4: continue   # 文字列として読み直す入れ子(bash -c・eval・$(…))は4段まで。find -exec・xargs(words)は段数に数えず、この深さでも見る
                    o2, u2 = bash_violations(payload, cwd[0], ctx, vars_, depth + 1); out += o2; unknown += u2
                else: todo.insert(0, (payload, []))
            for v, t in reds:
                try: raw = expand(v, t, ctx, vars_)
                except Unknown: unknown.append(v); continue
                r = check_path(raw, cwd_before, ctx, vars_)
                if r: out.append((">", raw, r))
        except Unknown as e: unknown.append(str(e))
    return out, unknown

def decide(payload, ctx):
    """(止める行の一覧, 判定できなかった物)。1つでもあれば止める。"""
    tool = payload.get("tool_name") or ""; ti = payload.get("tool_input") or {}; cwd = str(payload.get("cwd") or ctx["work"])
    if tool in ("Write", "Edit", "MultiEdit", "NotebookEdit"):
        p = ti.get("file_path") or ti.get("notebook_path")
        if not p: return [], ["no file path / 書き先が無い"]   # 判定できない入力として記録に残す(通す)
        p = str(p)
        if p.startswith("~"): p = ctx["home"] + p[1:]
        r = check_path(p, cwd, ctx)
        return ([(tool, p, r)] if r else []), []
    if tool == "Bash": return bash_violations(str(ti.get("command") or ""), cwd, ctx)
    return [], []

def message(v):
    op, raw, (rp, expired) = v
    return (f"Blocked / 止めました: outside the project / プロジェクトの外を触ろうとしています ({op}: {rp})\n"
            "Rule: the AI may not create or change files outside this project; each outside path needs the owner's explicit permission. / "
            "決まり: AI はこのプロジェクトの外にファイルやフォルダを作らない・変えない。外は1件ごとに持ち主の許可が要ります。\n"
            + ("A permit for this path exists but has expired. Ask the owner to renew it. / 許可の一覧にこの道がありますが期限が切れています(expired)。持ち主に改めて許可を取り、期限を更新してもらってください。" if expired else
               "To allow it: ask the owner, then have them add path / approval / date to .claude/outside_guard_permit.json (the allow list cannot be overridden by environment variables). Or keep the work inside the project or /tmp. / "
               "通すには: 持ち主に許可を取り、.claude/outside_guard_permit.json に path・approval・date を書いてもらってください(許可の一覧は環境変数で上書きできません)。プロジェクトの中か /tmp で済む形にできるなら、そちらへ。"))

def log(ctx, row):
    try:
        p = Path(ctx["log"]); w = os.path.realpath(ctx["work"]); d = os.path.realpath(p.parent)
        if not (d == w or d.startswith(w.rstrip(os.sep) + os.sep)): return   # 記録の置き場がリンクなどでプロジェクトの外へ出るなら書かない
        p.parent.mkdir(parents=True, exist_ok=True)
        if os.path.islink(p) and not os.path.realpath(p).startswith(w.rstrip(os.sep) + os.sep): return
        if p.exists() and os.stat(p).st_nlink > 1: return   # ハードリンクの記録は、外の名前からも同じ中身が見えるので書かない
        with open(p, "a", encoding="utf-8") as f: f.write(json.dumps({"time": ctx["now"].isoformat(timespec="seconds"), **row}, ensure_ascii=False) + "\n")
    except OSError: pass

def run(raw, ctx=None):
    """(終了コード, 標準エラーの文)。どんな入力でも落ちない(落ちたら通して記録)。"""
    ctx = ctx or make_ctx()
    try:
        payload = json.loads(raw)
        if not isinstance(payload, dict): raise ValueError("JSON が辞書でない")
        vio, unk = decide(payload, ctx)
        if vio:
            for v in vio: log(ctx, {"result": "blocked", "tool": payload.get("tool_name"), "op": v[0], "path": v[2][0], "raw": v[1][:200], "command": str((payload.get("tool_input") or {}).get("command") or "")[:300], "session": str(payload.get("session_id") or "")[:40]})
            more = f"\n(ほかにも外を触る先が {len(vio) - 1} 件あります)" if len(vio) > 1 else ""
            return 2, message(vio[0]) + more
        if unk: log(ctx, {"result": "allowed (undecidable)", "tool": payload.get("tool_name"), "unknown": unk[:3], "command": str((payload.get("tool_input") or {}).get("command") or "")[:300]})
        return 0, ""
    except Exception as e:  # noqa: BLE001 (フックの故障で作業を止めない)
        log(ctx, {"result": "crashed (allowed)", "reason": f"{type(e).__name__}: {e}"[:200], "input": str(raw)[:200]})
        return 0, ""

def main(argv):
    if "--selftest" in argv:
        import outside_guard_selftest as T; return T.run()
    if "--check" in argv:
        i = argv.index("--check"); cmd = argv[i + 1]; cwd = argv[argv.index("--cwd") + 1] if "--cwd" in argv else os.getcwd()
        rc, err = run(json.dumps({"tool_name": "Bash", "tool_input": {"command": cmd}, "cwd": cwd}))
        print(err or "allowed / 通します"); return rc
    rc, err = run(sys.stdin.read())
    if err: sys.stderr.write(err + "\n")
    return rc

if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
