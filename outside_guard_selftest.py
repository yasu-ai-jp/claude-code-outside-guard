#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""outside_guard.py の試験(/tmp の仮のプロジェクト・仮のホームだけを使う。本物の外には何も作らない)。"""
import datetime, json, os, shutil, sys, tempfile
from pathlib import Path

def run():
    import outside_guard as H
    base = Path(os.path.realpath(tempfile.mkdtemp(prefix="guard_selftest_")))
    home = base / "home"; work = base / "work"; tmpok = base / "tmpok"
    for d in (home / "Documents", home / "Desktop", home / ".claude", work / ".claude", tmpok): d.mkdir(parents=True)
    os.symlink(work, home / "work-link"); os.symlink(home / "Documents", work / "link")
    now = datetime.datetime(2026, 11, 25, 12, 0, 0)
    ctx = H.make_ctx(home=str(home), work=str(work), tmp_roots=[str(tmpok)], env={"TMPDIR": str(tmpok)}, now=now)
    ok = [True]; n = [0]
    def chk(name, c):
        ok[0] &= bool(c); n[0] += 1; print(("OK  " if c else "NG  ") + name)
    def call(tool, cwd=None, **ti): return H.run(json.dumps({"tool_name": tool, "tool_input": ti, "cwd": str(cwd or work), "session_id": "s"}), ctx)
    def bash(cmd, cwd=None): return call("Bash", cwd, command=cmd)
    def stops(cmd, cwd=None): return bash(cmd, cwd)[0] == 2
    def passes(cmd, cwd=None): return bash(cmd, cwd)[0] == 0
    H_ = str(home); W_ = str(work)
    # ---- Write 系 ----
    for p, label in ((W_ + "/a.txt", "プロジェクトの中"), (H_ + "/.claude/projects/x/notes/m.md", "~/.claude"), (str(tmpok) + "/t", "一時のプロジェクト"), ("/dev/null", "/dev/null"), (H_ + "/work-link/new.txt", "~/work-link(リンク越しのプロジェクト)")):
        chk(f"Write は通る: {label}", call("Write", file_path=p, content="x")[0] == 0)
    for p, label in ((H_ + "/x.txt", "ホーム直下"), (H_ + "/Documents/x.txt", "Documents"), (H_ + "/Desktop/x.txt", "Desktop"), (W_ + "/link/x.txt", "リンク越しに外へ出る道"), (W_ + "/../x.txt", "../ でプロジェクトの外へ"), ("~/x.txt", "~ 始まり")):
        rc, err = call("Write", file_path=p, content="x"); chk(f"Write は止まる: {label}", rc == 2 and "outside_guard_permit.json" in err)
    for tool, key in (("Edit", "file_path"), ("MultiEdit", "file_path"), ("NotebookEdit", "notebook_path")):
        chk(f"{tool} も外は止まり、中は通る", call(tool, **{key: H_ + "/Documents/a"})[0] == 2 and call(tool, **{key: W_ + "/a"})[0] == 0)
    chk("相対の file_path は cwd から解く(プロジェクトの中=通る・外=止まる)", call("Write", file_path="a.txt")[0] == 0 and call("Write", cwd=home, file_path="a.txt")[0] == 2)
    # ---- Bash: 止める操作 ----
    D = "~/Documents/x"
    for c in (f"mkdir {D}", "mkdir -p $HOME/x", "mkdir -p ${HOME}/a/b", f"touch {D}", f"cp {W_}/a {D}", f"mv {W_}/a {D}", f"ditto {W_}/a {D}", f"rsync -a {W_}/a/ {D}/", f"ln -s {W_}/a {D}", f"echo x | tee {D}",
              f"install -m 755 {W_}/a {D}", f"rm {D}", f"rm -rf {D}", f"rmdir {D}", f"echo x > {D}", f"echo x >> {D}", f"echo x >| {D}", f"ls 2> {D}", f"ls &> {D}", f"cp -t ~/Documents {W_}/a",
              f"mv {D} {W_}/a", f"sed -i '' s/a/b/ {D}", f"sed -i.bak -e s/a/b/ {D}", "find ~/Documents -name x -delete", "find ~/Documents -exec rm {} +", f"curl -o {D} http://example.com", f"dd if=/dev/zero of=$HOME/Documents/x bs=1k count=1"):
        chk(f"Bash は止まる: {c[:60]}", stops(c))
    # 先のフォルダの別の書き方(--target-directory=・略した名前・値の直結・まとめた短いオプション)
    for c in ("cp --target-directory=~/Documents a", "mv --target-directory=~/Documents a", "cp --target=~ a",
              "cp --target-directory $HOME/Documents a", "mv --target-directory $HOME/Documents a", "cp --target-directory=/home/x/Documents a", "mv --target-directory /home/x a",
              "cp --target-directory=$HOME/Documents a", "ln --target-directory=$HOME/Documents a", "mv --target-directory=$HOME/Documents a", "install --target-directory=$HOME/Documents a",
              "cp --target=$HOME/Documents a", "cp --target-dir $HOME/Documents a", "cp -t$HOME/Documents a", "mv -t$HOME/Documents a", "ln -t$HOME/Documents a", "install -t$HOME/Documents a",
              "cp -at $HOME/Documents a", "cp -at$HOME/Documents a", "cp -vt ~/Documents a",
              # 値を取るオプションの値の中の t を -t と読まない(読むと本当の先が抜ける)
              "cp -S.txt a $HOME/Documents/b", "install -otom a $HOME/Documents/b", "cp -S -t a $HOME/Documents/b", "cp --suffix -t a $HOME/Documents/b", "mv -S.t a $HOME/Documents/b", "ln -sS.t a $HOME/Documents/b",
              # --backup の値は任意(次の引数を値として飛ばすと先が抜ける)
              "cp --backup a $HOME/Documents/b", "ln --backup -s a $HOME/Documents/b", "install --backup a $HOME/Documents/b", "cp --backup -t $HOME/Documents a",
              # 値を取らない名前・略した名前のあとの -t を飛ばさない
              "install --strip -t $HOME/Documents a", "cp --s -t $HOME/Documents a", "install --str -t $HOME/Documents a", "mv --v -t $HOME/Documents a", "install --mode 755 -t $HOME/Documents a",
              # 値を取るオプションが飲んだ値("-t" という文字列)のあとの元を落とさない
              "mv --suf -t $HOME/Documents/a b", "mv -vS -t $HOME/Documents/a b", "mv -S -t $HOME/Documents/a b", "cp -vS -t a $HOME/Documents/b", "install -m -t a $HOME/Documents/b",
              # install -d は引数が全部作るフォルダ・macOS の install -M は記録の書き先
              "install -d $HOME/Documents/a d", "install -dm 755 $HOME/Documents/a d", "install --directory $HOME/Documents/a d", "install -M $HOME/Documents/log a b", "install -M$HOME/Documents/log a b", "install -vM $HOME/Documents/log a b"):
        chk(f"Bash は止まる(先のフォルダの書き方): {c[:60]}", stops(c))
    for c in (f"mv --target-directory={W_}/d a", f"cp --target-directory {W_}/d a", f"mv --target-directory {W_}/d a", "cp --target-directory=sub a", "mv --target-directory sub a",
              f"cp --target-directory={W_}/d a", f"cp -t{W_}/d a", f"cp -at {W_}/d a", f"mv --target={W_}/d a", "cp -a a b", "cp -v a b", "cp -S.txt a b", f"install -m 755 -o 0 -g 0 -t {W_}/d a", "mv -S .bak a b",
              # 別のオプションの値の "-t"・-- の後の "-t" を先と読まない(止めすぎ)
              "cp -S -t ~/Documents/a b", "cp -- -t b", "cp --suffix -t ~/Documents/a b", "mv -S ~/Documents/x -t d a", "mv --suffix=~/x a b"):
        chk(f"Bash は通る(先のフォルダが中): {c[:60]}", passes(c))
    # 「-」という名のファイルを書き先にする形(cp・mv・ln・install の - は標準出力ではない)
    for c in ("cd ~/Documents && cp a -", "cd ~/Documents && mv a -", "cd ~/Documents && ln -s a -", "cd ~/Documents && install a -"):
        chk(f"Bash は止まる(- という名の書き先): {c[:60]}", stops(c))
    for c in ("cp a -", "install -d d e", "install -m 755 a b", "echo x | tee -"):
        chk(f"Bash は通る(中の - と install): {c[:60]}", passes(c))
    chk("cd ~ && mkdir x は止まる", stops("cd ~ && mkdir x"))
    chk("cd ~/Documents; touch a は止まる", stops("cd ~/Documents; touch a"))
    chk("cd で外へ出てから相対パスのリダイレクト", stops("cd ~ && echo x > f"))
    chk("サブシェル (cd ~ && touch a) も止まる", stops("(cd ~ && touch a)"))
    chk("変数に入れた外の道 D=~/x; mkdir $D は止まる", stops("D=~/x; mkdir $D"))
    chk("export つきの変数も止まる", stops("export D=$HOME/x && mkdir $D"))
    chk("heredoc で外へ書く cat > ~/f <<EOF は止まる", stops("cat > ~/f <<EOF\nbody\nEOF"))
    chk("プロジェクトの中からリンク越しに外へ作る(touch link/a)は止まる", stops("touch link/a"))
    chk("&& でつないだ後ろの外への操作も止まる", stops(f"ls && echo ok && mkdir {D}"))
    chk("バッククォートの中の外への操作も止まる", stops(f"echo `mkdir {D}`"))
    # ---- Bash: 通す操作 ----
    for c in ("ls ~", "du -sh ~/Documents", "cat ~/Documents/a", "find ~ -name x", "find ~/Documents -type f", "stat ~/Documents", "grep -r a ~/Documents", f"cp ~/Documents/a {W_}/b",
              f"mkdir {W_}/new", f"mkdir -p {W_}/a/b/c && touch {W_}/a/b/c/f", "echo hi > /dev/null", "ls 2>&1", "ls 2>/dev/null", "echo '>' ; echo \">\" ; echo ' > ~/x'", "echo \"mkdir ~/x\"",
              "mkdir $TMPDIR/x", f"touch {tmpok}/a", "mkdir ~/.claude/x", "touch ~/'work-link'/a",
              "sed -n 1p ~/Documents/a", "sed s/a/b/ ~/Documents/a", f"cat > {W_}/f <<'EOF'\nmkdir ~/x\ntouch ~/y\nEOF", "git status", "python3 -c \"open('/home/x/y','w')\"", "ls | head", "cd ~ && ls", "cd ~ && du -sh Documents", "rm -rf nothing_here_in_work"):
        chk(f"Bash は通る: {c.splitlines()[0][:60]}", passes(c))
    chk("cd ~ してプロジェクトへ戻れば相対の操作は通る", passes(f"cd ~ && cd {W_} && mkdir x"))
    chk("cwd がプロジェクトの外のとき、相対パスの mkdir は止まる", stops("mkdir x", cwd=home))
    # ---- 許可の紙 ----
    pf = work / ".claude/outside_guard_permit.json"
    def permit(*es): pf.write_text(json.dumps({"allow": list(es)}, ensure_ascii=False), encoding="utf-8")
    ok_e = {"path": str(home / "Documents/ok"), "approval": "owner OK", "date": "2026-11-25"}
    permit(ok_e)
    chk("許可の紙にある道(期限内)は通る(Write・Bash とも)", call("Write", file_path=H_ + "/Documents/ok/a")[0] == 0 and passes("mkdir ~/Documents/ok/sub") and passes("echo x > ~/Documents/ok/f"))
    chk("許可の紙にない道は止まる", stops("mkdir ~/Documents/other") and call("Write", file_path=H_ + "/Documents/okx/a")[0] == 2)
    permit({**ok_e, "expires": "2026-11-25T11:59:59"}); rc, err = call("Write", file_path=H_ + "/Documents/ok/a")
    chk("期限切れは通さず、期限切れと知らせる", rc == 2 and "expired" in err)
    permit({**ok_e, "approval": "  "}); chk("承認の原文が空なら無効", call("Write", file_path=H_ + "/Documents/ok/a")[0] == 2)
    permit({**ok_e, "path": H_}, {**ok_e, "path": "/"}, {**ok_e, "path": str(base)}); chk("広すぎる道(ホーム・/・ホームの上)は無効", call("Write", file_path=H_ + "/Documents/a")[0] == 2 and call("Write", file_path="/etc/x")[0] == 2)
    permit({**ok_e, "expires": "2026-11-26T00:00:00", "date": "2026-11-24"}); chk("期限が先なら日付が前でも通る(期限が優先)", call("Write", file_path=H_ + "/Documents/ok/a")[0] == 0)
    pf.write_text("壊れ", encoding="utf-8"); chk("許可の紙が壊れていれば通さない(止める側に倒す)", call("Write", file_path=H_ + "/Documents/ok/a")[0] == 2)
    pf.unlink()
    os.environ["GUARD_OK"] = "1"; os.environ["PROJECT_OK"] = "1"; chk("環境変数では外せない(抜け道が無い)", stops("mkdir ~/x") and call("Write", file_path=H_ + "/x")[0] == 2)
    # ---- 壊れた入力・記録 ----
    for raw in ("", "not json", "[]", "null", '{"tool_name": "Bash", "tool_input": {"command": "mkdir \'x"}}', '{"tool_name": "Write", "tool_input": null}'):
        rc, err = H.run(raw, ctx); chk(f"壊れた入力は止めずに通す: {raw[:30]!r}", rc == 0 and err == "")
    rows = [json.loads(l) for l in Path(ctx["log"]).read_text(encoding="utf-8").split("\n") if l]
    chk("止めた件が .claude/outside_guard/blocked.jsonl に残る(道・操作・コマンド)", any(r.get("result") == "blocked" and r.get("op") == "mkdir" and r.get("path") for r in rows))
    chk("落ちた・読めない入力も記録に『落ちた(通した)』と残る", any("crashed" in str(r.get("result")) for r in rows))
    chk("判定できない変数(例 mkdir $UNKNOWN/x)は通して『判定できない』と記録", passes("mkdir $UNKNOWN_X/x") and any("undecidable" in str(r.get("result")) for r in [json.loads(l) for l in Path(ctx["log"]).read_text(encoding="utf-8").split("\n") if l]))
    # ---- Windows 形の道・空の変数・子プロセス ----
    # 止める=chk / 止められない=gap(通ってしまう形を、そのまま記録する。README の「止められないこと」の元)
    gaps = []
    def gap(name, cmd, cwd=None):
        passed = passes(cmd, cwd); gaps.append((name, cmd, passed)); print(("GAP " if passed else "IMPROVED ") + name + "  <- " + cmd.splitlines()[0][:60])
    def note(name, why): gaps.append((name, why, None)); print("GAP(未検証) " + name + "  <- " + why)
    for c in ("mkdir 'C:\\People\\X\\Desktop\\a'", "mkdir 'C:\\People\\X\\..\\Y'", "mkdir 'C:/home/X/a'", "touch 'C:\\PROGRA~1\\x'", "mkdir '\\\\?\\C:\\x'", "mkdir '\\\\server\\share\\x'", "cp a '//?/C:/x'", "mkdir D:/x",
              "mkdir /c/home/X/a", "mkdir /c/PROGRA~1/x", "mkdir /cygdrive/c/x", "touch /mnt/c/home/X/a"):
        chk(f"Windows 形・短縮名の道は止まる: {c[:50]}", stops(c))
    chk("Windows 形の file_path(Write)は止まる", call("Write", file_path="C:\\People\\X\\a.txt", content="x")[0] == 2 and call("Write", file_path="\\\\?\\C:\\x", content="x")[0] == 2)
    chk("引用符なしの C:\\People\\X\\..\\Y は、シェルが \\ を消して相対名にするのでプロジェクトの中として通す(正しい)", passes("mkdir C:\\People\\X\\..\\Y") and passes("mkdir PROGRA~1/x"))
    note("Windows のジャンクション・シンボリックリンクがプロジェクトの中から外を指す", "mac では実物を作れない。realpath が解く前提だが未検証。対応は macOS と Linux(README に記載)")
    note("8.3 短縮名(PROGRA~1 など)が実物の Windows で長い名前の別名になる", "mac では実物を作れない。短縮名のままの文字は中か外か判定できないので止める側(上の項目)")
    for c in ('rm -rf "$X/"', 'rm -rf "${X}/"', "X=; rm -rf \"$X/\"", 'unset X; rm -rf "$X/"', 'mv a "$X/"', "rm -rf ~", "rm -rf ~/", 'rm -rf "${HOME}/Documents/a"', 'rm -rf $HOME/', "rm -rf ~/Documents", "rm -rf ~root/x", "mkdir ~root/x",
              "find $X/ -delete"):
        chk(f"空の変数・~・\\${{HOME}} の展開で止まる: {c[:50]}", stops(c))
    for c in ("cd .. && mkdir x", "cd ../.. && touch x", "cd .. && cd .. && cd .. && mkdir x", "cd ../../../../../../ && touch x", "cd ~ && cd .. && mkdir x", "cd .. ; rm -rf x", "(cd .. && touch x)", "cd ..\nrm -rf y"):
        chk(f"cd .. を重ねて外へ出てから: {c.splitlines()[0][:50]}", stops(c))
    for c in ('rm -rf "$TMPDIR/x"', "rm -rf build", "rm -rf ./build/", 'X=build; rm -rf "$X/"', 'mkdir "$X"', 'cd .. && cd work && mkdir x'.replace("work", Path(W_).name)):
        chk(f"空の変数でも止めすぎない: {c[:50]}", passes(c))
    for c in ("bash -c 'mkdir ~/x'", 'sh -c "touch ~/x"', "bash -lc 'cd ~ && mkdir x'", "zsh -c 'echo x > ~/f'", "eval 'mkdir ~/x'", "bash -c \"bash -c 'mkdir ~/x'\"", "find . -exec mkdir ~/x \;", "find . -name a -exec cp {} ~/Documents/ \;",
              "find . -execdir touch ~/x \;", "xargs mkdir ~/x", "xargs -I{} cp {} ~/Documents/", "git -C ~/Documents init", "git -C ~/Documents commit -m x", "git -C ~/Documents/x clone http://example.com/a.git", "git clone http://example.com/a.git ~/Documents/x",
              "git init ~/Documents/x", "tar xf a.tar -C ~/Documents", "tar -xzf a.tgz --directory=$HOME/Documents", "unzip a.zip -d ~/Documents", "sudo bash -c 'mkdir ~/x'"):
        chk(f"子プロセスでも中身が見える形は止まる: {c[:50]}", stops(c))
    chk("cwd が外のとき git clone・tar x・unzip(行き先なし)は止まる", stops("git clone http://example.com/a.git", cwd=home) and stops("tar xf a.tar", cwd=home) and stops("unzip a.zip", cwd=home))
    for c in ("bash -c 'ls ~'", "bash -c 'mkdir x'", "bash -c 'cd ~ && ls'", "find . -name a -exec cat {} \;", "find . -exec rm {} \;", "xargs -I{} mv {} dest", "git -C . commit -m x", "git -C ~/Documents status", "git -C ~/Documents log -1", "git status", "git clone http://example.com/a.git x",
              "tar tf a.tar", "tar czf out.tgz dir", "tar xf a.tar -C $TMPDIR/x", "unzip -l a.zip", "unzip a.zip -d out", "eval 'ls ~'", "bash -c 'rm -rf build'"):
        chk(f"子プロセスの形でも、プロジェクトの中・読むだけは通す: {c[:50]}", passes(c))
    for name, c in (("python -c の中の書き込み", "python3 -c \"open('/home/x/y','w').write('')\""), ("heredoc で渡した python の書き込み", "python3 - <<'PY'\nopen('/home/x/y','w')\nPY"), ("パイプで渡した行き先を xargs が使う", "echo ~/x | xargs mkdir"),
                    ("xargs -a ファイル(行き先がファイルの中)", "xargs -a list.txt mkdir"), ("npm test(テストの副作用)", "npm test"), ("pytest(テストの副作用)", "python3 -m pytest"), ("make test(テストの副作用)", "make test"),
                    ("cargo test(テストの副作用)", "cargo test"), ("中身を見せないスクリプト", "./script.sh"), ("bash に別ファイルを渡す", "bash script.sh"), ("bash に here-string で渡す", "bash <<< 'mkdir ~/x'"),
                    ("$(…) が作る道", "mkdir $(echo ~/x)"), ("変数の中身を実行 bash -c \"$CMD\"", 'bash -c "$CMD"'), ("cd の行き先が未知の変数", 'cd "$X" && mkdir a'), ("cd の行き先が $(…)", "cd $(git rev-parse --show-toplevel) && mkdir a"),
                    ("空の変数の後ろに名前が続く(X が空だと /sub)", 'rm -rf "$X/sub"'), ("mkdir の行き先が未知の変数", "mkdir $UNKNOWN_Y/x"), ("pip が入れる場所", "pip install --target ~/x pkg"), ("npm が入れる場所", "npm install --prefix ~/x pkg"),
                    ("chmod・chown", "chmod -R 777 ~/Documents"), ("open・osascript", "open ~/Documents/a.txt")):
        gap(name, c)
    note("読んだ後で別の道具(自作の道具・拡張)が内部で書く場所", "コマンド文を読むだけの道具なので、中身が見えない物は判定できない")
    # ---- 誤停止の直しと漏れの直し ----
    for c in ('rm "$f"', 'rm -f "$LOG"', 'mv a "$DEST"', 'rm -rf "$DIR"/*', 'rm -rf "$DIR"', 'rm -rf $X/*', 'rm -rf "$X"', 'find "$DIR" -delete', 'find "$DIR" -name a -delete',
              "find .. -maxdepth 1 -exec ls -l {} +", "find ~ -maxdepth 1 -exec cat {} \;", "rsync -n -a ~/Documents/ ./x/", "rsync -avn a/ ~/Documents/b/", "rsync --dry-run -a a/ ~/Documents/b/", "git -C ~ config --get user.name",
              "git -C ~/Documents branch", "git -C ~/Documents tag -l", "git -C ~/Documents stash list", "git -C ~/Documents worktree list", "(cd .. && pwd); touch x", "(cd ~ && ls); mkdir y"):
        chk(f"止めすぎない(通して記録だけ・読むだけ・サブシェルを抜けたら戻す): {c[:60]}", passes(c))
    chk("cd .. > f は(cd の前=プロジェクトの中なので)通す", passes("cd .. > f"))
    chk("cd ..; cd プロジェクト > f は(2つ目の cd の前=プロジェクトの外なので)止まる", stops("cd ..; cd " + Path(W_).name + " > f"))
    chk("cd ~; echo x > f は止まる・サブシェルの外の cd は残る", stops("cd ~; echo x > f") and stops("(cd ~); (cd ..); cd ..; touch x"))
    for c in ("curl -o../x http://example.com", "curl -o ../x http://example.com", "wget -O../x http://example.com", "wget -P../d http://example.com", "git worktree add ~/Documents/wt", "git -C ~/Documents worktree add b",
              "git init --separate-git-dir ~/Documents/g x", "git --git-dir=$HOME/Documents/.git add a", "git --work-tree=$HOME/Documents commit -m x", "git --git-dir ~/Documents/.git commit -m x", "nice mkdir ~/x", "nice -n 5 touch ~/x",
              "timeout 10 mkdir ~/x", "timeout -s KILL 10 touch ~/x", "sudo -u root mkdir ~/x", "env -u FOO mkdir ~/x", "ionice -c 3 touch ~/x", 'echo "$(mkdir ~/x)"', 'echo "a $(touch ~/y) b"', "sort -o ~/Documents/o in.txt", "sort -o../s in.txt", "sort --output=$HOME/o in.txt",
              "tar czf ~/Documents/a.tgz dir", "tar -czf ~/Documents/a.tgz dir", "tar --create --file=$HOME/Documents/a.tar dir", "tar cf - dir | tar xf - -C ~/Documents", "zip ~/Documents/a.zip f", "zip -r ~/Documents/a f", "zip -r -q ../a.zip f"):
        chk(f"漏れを直した形は止まる: {c[:60]}", stops(c))
    for c in ("tar czf a.tgz dir", "tar -czf out/a.tgz dir", "tar cf - dir", "tar tzf ~/Documents/a.tgz", "zip -r a.zip f", "sort in.txt", "sort -o out.txt in.txt", "echo \"$(date)\"", "nice ls ~", "timeout 5 ls ~", "sudo -u root ls ~", "git --git-dir=.git status",
              "git worktree add wt", "git init --separate-git-dir g x", "curl -o out.html http://example.com", "wget -O out.html http://example.com", "git -C ~/Documents status"):
        chk(f"漏れの直しで止めすぎない: {c[:60]}", passes(c))
    # ---- 読むだけの git・tar -O・docker cp ----
    for c in ("config user.name", "config --get user.name", "config --get-all x", "config --list", "config -l", "config --global user.name", "config get user.name", "config list",
              "branch --contains HEAD", "tag --contains HEAD", "branch --list", "tag --list", "tag -l v1", "branch -a", "branch -vv", "branch --merged main", "tag --points-at HEAD", "branch --show-current", "tag -n", "tag -v v1"):
        chk(f"外の git の読むだけは通す: git -C ~/Documents {c}", passes("git -C ~/Documents " + c))
    for c in ("config user.name Bob", "config --global user.name Bob", "config --unset user.name", "config --add a b", "config -e", "config --list --edit", "config set a b", "config unset a",
              "branch newb", "branch -d x", "branch -D x", "branch -m a b", "branch -f a b", "branch -u origin/x", "branch -t newb origin/x", "tag v1", "tag v1 HEAD", "tag -a v1", "tag -a v1 -m x", "tag -d v1", "tag -s v1", "tag -ld v1"):
        chk(f"外の git の書き込みは止める: git -C ~/Documents {c}", stops("git -C ~/Documents " + c))
    for c in ("tar -xOf a.tar x", "tar xOf a.tar x", "tar -xzOf a.tgz x", "tar --to-stdout -xf a.tar", "tar -xf a.tar -O"):
        chk(f"tar -O(標準出力へ出すだけ)は外のフォルダからでも通す: {c}", passes(c, cwd=home))
    chk("-O が無い tar x は、cwd が外なら今までどおり止める", stops("tar -xf a.tar x", cwd=home) and stops("tar xvf a.tar -C ~/Documents"))
    for c in ("docker cp c:/x ../out", "docker cp c:/x ~/Documents/out", "docker cp mycont:/x /tmp/../home/o", "docker cp -a c:/x ~/Documents/o", "docker container cp c:/x ~/Documents/o", "podman cp c:/x ~/Documents/o"):
        chk(f"docker cp でホストの外へ書く形は止める: {c}", stops(c))
    chk("docker cp: cwd が外のとき c:/x . は止まる", stops("docker cp c:/x .", cwd=home))
    for c in ("docker cp c:/x out", "docker cp c:/x ./out", "docker cp c:/x -", "docker cp ./a c:/x", "docker cp ~/Documents/a c:/x", "docker ps"):
        chk(f"docker cp: プロジェクトの中・コンテナの中・標準出力は通す: {c}", passes(c))
    # ---- git は「通す物の一覧」・tar -C の全部・rsync の2形 ----
    for c in ("branch --sort -committerdate", "branch --sort=-committerdate", "tag --list --sort -version:refname", "status", "log -1", "diff HEAD", "show HEAD", "config user.name", "remote -v", "remote show origin",
              "remote get-url origin", "stash list", "rev-parse HEAD", "ls-files", "reflog", "symbolic-ref HEAD", "-c x=y status", "--no-pager log", "tag -n", "branch -a", "config --global --get user.name"):
        chk(f"外の git: 一覧に当たる読むだけは通す: git -C ~/Documents {c}", passes("git -C ~/Documents " + c))
    for c in ("remote add o http://x", "remote remove o", "remote set-url o x", "add file", "commit -m x", "push", "fetch", "pull", "checkout x", "stash", "config --global user.name X", "config --list --edit", "diff --output=out", "log --output=o",
              "show -O foo", "branch --sort -x newb", "reflog expire", "symbolic-ref HEAD refs/x", "foo-bar", "config --file x a b", "config --comment x a b"):
        chk(f"外の git: 一覧に無い物・書き込みは止める: git -C ~/Documents {c}", stops("git -C ~/Documents " + c))
    for c in ("cd ~/Documents && git add file", "cd ~/Documents && git commit -m x", "cd ~/Documents && git remote add o x"):
        chk(f"cd で外へ出てからの git の書き込みも止める: {c}", stops(c))
    chk("cd で外へ出てからの git の読むだけは通す", passes("cd ~/Documents && git status") and passes("cd ~/Documents && git log -1"))
    chk("cwd が外のときの git add・commit は止め、status は通す", stops("git add f", cwd=home) and stops("git commit -m x", cwd=home) and passes("git status", cwd=home))
    for c in ("git add file", "git commit -m x", "git push", "git remote add o http://x", "git config user.name X", "git -C . commit -m x", "git --version"):
        chk(f"プロジェクトの中の git は止めない: {c}", passes(c))
    for c in ("git config --global user.name X", "git config --system a b", "git config --global --unset user.name", "git config --file ~/x a b"):
        chk(f"-C が無くても、家・システム・外のファイルへ値を書く git config は止める: {c}", stops(c))
    chk("git config --global の読み取りは通す", passes("git config --global --get user.name") and passes("git config --global user.name"))
    for c in ("tar -xf a.tar -C ~/Documents -C more", "tar -xf a.tar -C out -C ~/Documents", "tar -xf a.tar --directory out --directory ~/Documents", "tar -xf a.tar -C ~/Documents --directory=more", "tar -xf a.tar -C../x", "tar -xf a.tar -C out -C ../../x"):
        chk(f"tar の -C が何回出ても全部見る(どれかが外なら止める): {c}", stops(c))
    chk("tar の -C は前の -C からの相対で1通りに解く(sub の次の ../output はプロジェクトの中。ここは許可外の親の下で試す)", passes("tar -xf a.tar -C sub -C ../output") and passes("tar -xf a.tar -C sub -C ../output -C ../more") and stops("tar -xf a.tar -C sub -C ../../x") and stops("tar -xf a.tar -C sub -C ../.. -C x") and stops("tar -xf a.tar -C sub -C /etc/x") and stops("tar -xf a.tar -C sub -C ~/x"))
    chk("tar の -C が全部プロジェクトの中なら通す", passes("tar -xf a.tar -C out -C more") and passes("tar -xf a.tar -C out"))
    for c in ('rsync -a --log-file=$HOME/Documents/l src/ dst/', "rsync -a --log-file ~/Documents/l src/ dst/", "rsync -an --log-file ~/Documents/l src/ dst/", "rsync -a --remove-source-files ~/Documents/src/ dst/",
              "rsync -a --remove-source-files ~/Documents/a ~/Documents/b dst/"):
        chk(f"rsync の --log-file の先・--remove-source-files のコピー元が外なら止める: {c}", stops(c))
    for c in ("rsync -an --remove-source-files ~/Documents/src/ dst/", "rsync -a --remove-source-files src/ dst/", "rsync -a --remove-source-files host:~/Documents/src dst/", "rsync -a --log-file=out.log src/ dst/", "rsync -a src/ dst/"):
        chk(f"rsync: 試し流し・中の元・ホスト指定・中のログは通す: {c}", passes(c))
    rows2 = [json.loads(l) for l in Path(ctx["log"]).read_text(encoding="utf-8").split("\n") if l]
    passes('cd "$ZZ_UNKNOWN" && touch a')
    rows3 = [json.loads(l) for l in Path(ctx["log"]).read_text(encoding="utf-8").split("\n") if l]
    chk("cd の行き先が未知の変数のときも、通して『判定できない』と記録に残す", len(rows3) == len(rows2) + 1 and "undecidable" in str(rows3[-1].get("result")))
    n0 = len([1 for l in Path(ctx["log"]).read_text(encoding="utf-8").split("\n") if l]); okp = passes('rm "$QQ_F"')
    chk("変数1個だけの rm・mv・find -delete は、止めずに『判定できない』と記録に残す", okp and len([1 for l in Path(ctx["log"]).read_text(encoding="utf-8").split("\n") if l]) == n0 + 1)
    for c in ('X=build; X=$(pwd)x; rm -rf "$X/"', 'export X=build; export X=$(date); rm -rf "$X/"', 'X=a; X=${Y:-z}; rm -rf "$X/"'):
        chk(f"展開できない値を入れ直したら古い値を捨てる(分からない=止める): {c[:55]}", stops(c))
    chk("展開できる値の入れ直しは新しい値で判定する", passes('X=a; X=build; rm -rf "$X/"') and passes('X=~/Documents/x; X=sub; rm -rf "$X/"'))
    for name, c in (("パイプや & の中の cd", "true | cd ..; ls"), ("command -- の後ろ", "command -- mkdir ~/x"), ("env -C の行き先", "env -C ~ touch a"), ("GIT_DIR の環境変数", "GIT_DIR=$HOME/Documents/.git git add a"),
                    ("GIT_WORK_TREE の環境変数", "GIT_WORK_TREE=$HOME/Documents git checkout ."), ("tar -fa.tar の直結", "tar -f$HOME/Documents/a.tar -c d"), ("sort --output ファイル", "sort --output ~/Documents/o in.txt")):
        gap(name, c)
    for name, c in (("読むだけなのに止まる: find -exec sort", "find ~ -maxdepth 1 -exec sort {} +"), ("読むだけなのに止まる: zip -sf", "zip -sf ~/Documents/a.zip")):
        chk(name + "(止めすぎ・既知。止める側に倒している)", stops(c))
    # git が出力をファイルへ書く形(-o・--output・--output-directory・bundle create)は、その先を見る
    for c in ("git archive -o ~/Documents/x.tar HEAD", "git archive --output=~/Documents/x.tar HEAD", "git archive -o$HOME/Documents/x.tar HEAD", "git format-patch -o ~/Documents/p HEAD~1",
              "git format-patch --output-directory=$HOME/Documents/p HEAD~1", "git diff --output=$HOME/Documents/o.txt", "git log --output ~/Documents/o.txt", "git show --output=../o HEAD", "git bundle create ~/Documents/b.bundle HEAD"):
        chk(f"git の出力ファイルの先が外なら止める: {c}", stops(c))
    for c in ("git archive -o out.tar HEAD", "git format-patch -o patches HEAD~1", "git diff --output=o.txt", "git bundle create b.bundle HEAD", f"git archive -o {tmpok}/x.tar HEAD", "git commit -o a -m x"):
        chk(f"git の出力ファイルの先が中なら通す: {c}", passes(c))
    # 記録の置き場がリンクで外を指すなら、記録を書かない(外へ書かない)
    lk = base / "logwork"; (lk / ".claude").mkdir(parents=True); outside_log = base / "outside_log"; outside_log.mkdir()
    os.symlink(outside_log, lk / ".claude" / "outside_guard")
    ctx_l = dict(ctx); ctx_l["work"] = str(lk); ctx_l["log"] = str(lk / ".claude" / "outside_guard" / "blocked.jsonl")
    H.run(json.dumps({"tool_name": "Bash", "tool_input": {"command": "mkdir ~/x"}, "cwd": str(lk)}), ctx_l)
    chk("記録の置き場がリンクでプロジェクトの外を指すときは、記録を書かない", not any(outside_log.iterdir()))
    # 元だけの rsync は一覧を出すだけなので通す。書き先がある rsync は今までどおり
    chk("元だけの rsync(一覧を出すだけ)は通す", passes("rsync --list-only ~/Documents/") and passes("rsync ~/Documents/") and passes("rsync -a ~/Documents/x") and stops("rsync -a a ~/Documents/x"))
    # 許可の紙の型が壊れていても、落ちて通さない(許可なしとして止める)
    pm = Path(ctx["permit"]); keep = pm.read_text(encoding="utf-8") if pm.exists() else None
    for bad in ('{"allow": 5}', '{"allow": {"path": "~/Documents"}}', '[1, 2]', '{"allow": ["x", 3, null]}', '"str"'):
        pm.write_text(bad, encoding="utf-8"); chk(f"許可の紙の型が壊れていても止める: {bad}", stops("mkdir ~/Documents/x"))
    if keep is None: pm.unlink()
    else: pm.write_text(keep, encoding="utf-8")
    # 記録がハードリンク(外の名前からも見える)なら書かない
    hw = base / "hlwork"; hl = hw / H.LOG_REL; hl.parent.mkdir(parents=True); ext = base / "ext_log.jsonl"; ext.write_text("", encoding="utf-8")
    os.link(ext, hl)   # 本体の記録の置き場そのもの(LOG_REL)をハードリンクにする
    ctx_h = dict(ctx); ctx_h["work"] = str(hw); ctx_h["log"] = str(hl)
    rc_h = H.run(json.dumps({"tool_name": "Bash", "tool_input": {"command": "mkdir ~/x"}, "cwd": str(hw)}), ctx_h)[0]
    chk("記録がハードリンクのときは書かない(止める判定は変わらない)", rc_h == 2 and ext.read_text(encoding="utf-8") == "")
    # unzip の読むだけのオプションは、まとめた形(-qt・-lv)でも通す。展開は今までどおり
    chk("外の cwd で unzip -qt・-lv は通し、unzip -q は止める", passes("unzip -qt a.zip", cwd=home) and passes("unzip -lv a.zip", cwd=home) and stops("unzip -q a.zip", cwd=home))
    # date だけの許可は、その日の最後の1秒の途中でも有効
    pm = Path(ctx["permit"]); keep = pm.read_text(encoding="utf-8") if pm.exists() else None
    pm.write_text(json.dumps({"allow": [{"path": str(home / "Documents" / "dd"), "approval": "owner OK", "date": "2026-11-25"}]}, ensure_ascii=False), encoding="utf-8")
    def at(t): c2 = dict(ctx); c2["now"] = t; return H.run(json.dumps({"tool_name": "Bash", "tool_input": {"command": f"mkdir {home}/Documents/dd/x"}, "cwd": str(work)}), c2)[0]
    chk("date だけの許可は 23:59:59.5 でも通し、翌日 0 時で止める", at(datetime.datetime(2026, 11, 25, 23, 59, 59, 500000)) == 0 and at(datetime.datetime(2026, 11, 26, 0, 0, 0)) == 2)
    if keep is None: pm.unlink()
    else: pm.write_text(keep, encoding="utf-8")
    # シェルの入れ子が4段に達しても、その内側の find -exec・xargs の子は見る(段数に数えない)。5段目の bash -c の中身は見ない(README の限界)
    import shlex
    def nest(c, k):
        for _ in range(k): c = "bash -c " + shlex.quote(c)
        return c
    chk("4段の入れ子の内側の find -exec・xargs の子も止める(3段・4段とも)", all(stops(nest(c, k)) for c in ("find . -exec mkdir ~/x \\;", "xargs mkdir ~/x") for k in (3, 4)))
    chk("4段の入れ子の内側の find -exec・xargs の読むだけの子は通す", all(passes(nest(c, 4)) for c in ("find . -exec pwd \\;", "xargs pwd")))
    chk("5段目の bash -c の中身は見ない(README の限界のとおり)", passes(nest("mkdir ~/x", 5)) and stops(nest("mkdir ~/x", 4)))
    # 書き先が欠けた Write は通すが、判定できない物として記録に残す
    lg = Path(ctx["log"]); before = lg.read_text(encoding="utf-8") if lg.exists() else ""
    rc_w = H.run(json.dumps({"tool_name": "Write", "tool_input": {}}), ctx)[0]
    after = lg.read_text(encoding="utf-8") if lg.exists() else ""
    chk("書き先が欠けた Write は通し、判定できない物として記録する", rc_w == 0 and "書き先が無い" in after[len(before):])
    # unzip -z(コメントの表示だけ)は外の cwd でも通す
    chk("外の cwd で unzip -z(コメントの表示)は通す", passes("unzip -z a.zip", cwd=home) and passes("unzip -qz a.zip", cwd=home))
    chk("外の cwd でも読むだけの git check-attr・check-ignore は通す", passes("git check-attr -a -- a.txt", cwd=home) and passes("git check-ignore -v a.txt", cwd=home))
    # find の結果をファイルへ書く形と、rsync の作業用・控え・途中のフォルダ
    for c in ("find . -fprint ~/Documents/o", "find . -name a -fprint0 ~/Documents/o", "find . -fprintf ~/Documents/o %p", "find . -fls ~/Documents/o",
              "rsync -a --backup-dir=~/Documents/b a/ b/", "rsync -a --backup-dir ~/Documents/b a/ b/", "rsync -a --temp-dir ~/Documents/t a/ b/", "rsync -a -T ~/Documents/t a/ b/",
              "rsync -a --partial-dir=" + H_ + "/Documents/p a/ b/", "rsync -a --backup-dir=../../x a/ b/"):
        chk(f"Bash は止まる: {c[:60]}", stops(c))
    for c in ("find . -fprint o.txt", "find . -fls " + str(tmpok) + "/o", "rsync -a --backup-dir=bk a/ b/", "rsync -a --partial-dir=.p a/ b/", "rsync -n -a --backup-dir=~/Documents/b a/ b/"):
        chk(f"Bash は通る: {c[:60]}", passes(c))
    chk("rsync の1つのファイルの上書きでも、相対の控えの先(書き先のフォルダの下)を見る", stops("rsync -ab --backup-dir=../../x src/f dst/r.txt") and passes("rsync -ab --backup-dir=backups src/f dst/r.txt"))
    chk("find -name '-fprint' のような値は書き先と読まない", passes("find ~ -name -fprint -a -print", cwd=home))
    chk("rsync の相対の --temp-dir は今の場所からも数える・-T値 の直結も見る", stops("rsync -a --temp-dir=../../x src.bin dst/") and stops("rsync -a -T../../x src.bin dst/") and stops("rsync -a -T" + H_ + "/Documents/t a/ b/") and passes("rsync -a --temp-dir=scratch src.bin dst/"))
    (work / "dstdir").mkdir(exist_ok=True)
    chk("rsync の書き先が今あるフォルダなら、相対の控えはそのフォルダから数える(末尾の / が無くても止めすぎない)", passes("rsync -ab --backup-dir=../backups src/ dstdir"))
    chk("find -name '-delete' のような値は消す指定と読まない・本物の -delete は止める", passes("find . -name -delete -print", cwd=home) and stops("find . -name a -delete", cwd=home) and stops("find . -name -fprint -fprint ~/Documents/o"))
    gap("xargs の標準入力から来る引数", "git ls-files | xargs rm")
    gap("sed の w コマンド・perl -pi・awk の中のリダイレクト", "sed -n 'w ~/o' a; perl -pi -e s/a/b/ ~/Documents/x; awk '{print > \"/etc/x\"}' a")
    gap("truncate・shred", "truncate -s 0 ~/Documents/x; shred ~/Documents/x")
    gap("curl … | bash(取ってきた物が書く場所)", "curl -s http://example.com/i.sh | bash")
    gap("ssh・scp(別の機械・外への送り)", "scp a host:~/x; ssh host 'mkdir x'")
    gap("cd - と $OLDPWD", "cd -; cd $OLDPWD; touch x")
    gap("docker のマウント(docker run -v)・cp の前に docker の設定が付く形(docker -H h cp)", "docker run -v ~/Documents/x:/x img; docker -H h cp c:/x ~/Documents/o")
    shutil.rmtree(base, ignore_errors=True)
    print(f"{n[0]} 項目 " + ("全部OK" if ok[0] else "失敗あり") + f" / 止められない形・未検証の記録 {len(gaps)} 件(うち、いま止められるようになった物 {sum(1 for g in gaps if g[2] is False)} 件)"); return 0 if ok[0] else 1

if __name__ == "__main__":   # 直接流しても試験が走る
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    sys.exit(run())
