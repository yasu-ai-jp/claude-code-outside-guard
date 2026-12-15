//! selftest の入力の表(Python 版 outside_guard_selftest.py の for の表を、機械で写した物。手で直さない)。
//! `{W_}` `{H_}` `{D}` `{tmpok}` `{home}` は、試験の実行時に仮の場所へ置き換える。名前の L<数字> は元の行番号。
/// 元の 28 行目の表
pub const L28: &[(&str, &str)] = &[
    ("Edit", "file_path"),
    ("MultiEdit", "file_path"),
    ("NotebookEdit", "notebook_path"),
];

/// 元の 33 行目の表
pub const L33: &[&str] = &[
    "mkdir {D}",
    "mkdir -p $HOME/x",
    "mkdir -p ${HOME}/a/b",
    "touch {D}",
    "cp {W_}/a {D}",
    "mv {W_}/a {D}",
    "ditto {W_}/a {D}",
    "rsync -a {W_}/a/ {D}/",
    "ln -s {W_}/a {D}",
    "echo x | tee {D}",
    "install -m 755 {W_}/a {D}",
    "rm {D}",
    "rm -rf {D}",
    "rmdir {D}",
    "echo x > {D}",
    "echo x >> {D}",
    "echo x >| {D}",
    "ls 2> {D}",
    "ls &> {D}",
    "cp -t ~/Documents {W_}/a",
    "mv {D} {W_}/a",
    "sed -i '' s/a/b/ {D}",
    "sed -i.bak -e s/a/b/ {D}",
    "find ~/Documents -name x -delete",
    "find ~/Documents -exec rm {} +",
    "curl -o {D} http://example.com",
    "dd if=/dev/zero of=$HOME/Documents/x bs=1k count=1",
];

/// 元の 38 行目の表
pub const L38: &[&str] = &[
    "cp --target-directory=~/Documents a",
    "mv --target-directory=~/Documents a",
    "cp --target=~ a",
    "cp --target-directory $HOME/Documents a",
    "mv --target-directory $HOME/Documents a",
    "cp --target-directory=/home/x/Documents a",
    "mv --target-directory /home/x a",
    "cp --target-directory=$HOME/Documents a",
    "ln --target-directory=$HOME/Documents a",
    "mv --target-directory=$HOME/Documents a",
    "install --target-directory=$HOME/Documents a",
    "cp --target=$HOME/Documents a",
    "cp --target-dir $HOME/Documents a",
    "cp -t$HOME/Documents a",
    "mv -t$HOME/Documents a",
    "ln -t$HOME/Documents a",
    "install -t$HOME/Documents a",
    "cp -at $HOME/Documents a",
    "cp -at$HOME/Documents a",
    "cp -vt ~/Documents a",
    "cp -S.txt a $HOME/Documents/b",
    "install -otom a $HOME/Documents/b",
    "cp -S -t a $HOME/Documents/b",
    "cp --suffix -t a $HOME/Documents/b",
    "mv -S.t a $HOME/Documents/b",
    "ln -sS.t a $HOME/Documents/b",
    "cp --backup a $HOME/Documents/b",
    "ln --backup -s a $HOME/Documents/b",
    "install --backup a $HOME/Documents/b",
    "cp --backup -t $HOME/Documents a",
    "install --strip -t $HOME/Documents a",
    "cp --s -t $HOME/Documents a",
    "install --str -t $HOME/Documents a",
    "mv --v -t $HOME/Documents a",
    "install --mode 755 -t $HOME/Documents a",
    "mv --suf -t $HOME/Documents/a b",
    "mv -vS -t $HOME/Documents/a b",
    "mv -S -t $HOME/Documents/a b",
    "cp -vS -t a $HOME/Documents/b",
    "install -m -t a $HOME/Documents/b",
    "install -d $HOME/Documents/a d",
    "install -dm 755 $HOME/Documents/a d",
    "install --directory $HOME/Documents/a d",
    "install -M $HOME/Documents/log a b",
    "install -M$HOME/Documents/log a b",
    "install -vM $HOME/Documents/log a b",
];

/// 元の 54 行目の表
pub const L54: &[&str] = &[
    "mv --target-directory={W_}/d a",
    "cp --target-directory {W_}/d a",
    "mv --target-directory {W_}/d a",
    "cp --target-directory=sub a",
    "mv --target-directory sub a",
    "cp --target-directory={W_}/d a",
    "cp -t{W_}/d a",
    "cp -at {W_}/d a",
    "mv --target={W_}/d a",
    "cp -a a b",
    "cp -v a b",
    "cp -S.txt a b",
    "install -m 755 -o 0 -g 0 -t {W_}/d a",
    "mv -S .bak a b",
    "cp -S -t ~/Documents/a b",
    "cp -- -t b",
    "cp --suffix -t ~/Documents/a b",
    "mv -S ~/Documents/x -t d a",
    "mv --suffix=~/x a b",
];

/// 元の 60 行目の表
pub const L60: &[&str] = &[
    "cd ~/Documents && cp a -",
    "cd ~/Documents && mv a -",
    "cd ~/Documents && ln -s a -",
    "cd ~/Documents && install a -",
];

/// 元の 62 行目の表
pub const L62: &[&str] = &[
    "cp a -",
    "install -d d e",
    "install -m 755 a b",
    "echo x | tee -",
];

/// 元の 75 行目の表
pub const L75: &[&str] = &[
    "ls ~",
    "du -sh ~/Documents",
    "cat ~/Documents/a",
    "find ~ -name x",
    "find ~/Documents -type f",
    "stat ~/Documents",
    "grep -r a ~/Documents",
    "cp ~/Documents/a {W_}/b",
    "mkdir {W_}/new",
    "mkdir -p {W_}/a/b/c && touch {W_}/a/b/c/f",
    "echo hi > /dev/null",
    "ls 2>&1",
    "ls 2>/dev/null",
    "echo '>' ; echo \">\" ; echo ' > ~/x'",
    "echo \"mkdir ~/x\"",
    "mkdir $TMPDIR/x",
    "touch {tmpok}/a",
    "mkdir ~/.claude/x",
    "touch ~/'work-link'/a",
    "sed -n 1p ~/Documents/a",
    "sed s/a/b/ ~/Documents/a",
    "cat > {W_}/f <<'EOF'\nmkdir ~/x\ntouch ~/y\nEOF",
    "git status",
    "python3 -c \"open('/home/x/y','w')\"",
    "ls | head",
    "cd ~ && ls",
    "cd ~ && du -sh Documents",
    "rm -rf nothing_here_in_work",
];

/// 元の 98 行目の表
pub const L98: &[&str] = &[
    "",
    "not json",
    "[]",
    "null",
    "{\"tool_name\": \"Bash\", \"tool_input\": {\"command\": \"mkdir 'x\"}}",
    "{\"tool_name\": \"Write\", \"tool_input\": null}",
];

/// 元の 110 行目の表
pub const L110: &[&str] = &[
    "mkdir 'C:\\People\\X\\Desktop\\a'",
    "mkdir 'C:\\People\\X\\..\\Y'",
    "mkdir 'C:/home/X/a'",
    "touch 'C:\\PROGRA~1\\x'",
    "mkdir '\\\\?\\C:\\x'",
    "mkdir '\\\\server\\share\\x'",
    "cp a '//?/C:/x'",
    "mkdir D:/x",
    "mkdir /c/home/X/a",
    "mkdir /c/PROGRA~1/x",
    "mkdir /cygdrive/c/x",
    "touch /mnt/c/home/X/a",
];

/// 元の 117 行目の表
pub const L117: &[&str] = &[
    "rm -rf \"$X/\"",
    "rm -rf \"${X}/\"",
    "X=; rm -rf \"$X/\"",
    "unset X; rm -rf \"$X/\"",
    "mv a \"$X/\"",
    "rm -rf ~",
    "rm -rf ~/",
    "rm -rf \"${HOME}/Documents/a\"",
    "rm -rf $HOME/",
    "rm -rf ~/Documents",
    "rm -rf ~root/x",
    "mkdir ~root/x",
    "find $X/ -delete",
];

/// 元の 120 行目の表
pub const L120: &[&str] = &[
    "cd .. && mkdir x",
    "cd ../.. && touch x",
    "cd .. && cd .. && cd .. && mkdir x",
    "cd ../../../../../../ && touch x",
    "cd ~ && cd .. && mkdir x",
    "cd .. ; rm -rf x",
    "(cd .. && touch x)",
    "cd ..\nrm -rf y",
];

/// 元の 124 行目の表
pub const L124: &[&str] = &[
    "bash -c 'mkdir ~/x'",
    "sh -c \"touch ~/x\"",
    "bash -lc 'cd ~ && mkdir x'",
    "zsh -c 'echo x > ~/f'",
    "eval 'mkdir ~/x'",
    "bash -c \"bash -c 'mkdir ~/x'\"",
    "find . -exec mkdir ~/x \\;",
    "find . -name a -exec cp {} ~/Documents/ \\;",
    "find . -execdir touch ~/x \\;",
    "xargs mkdir ~/x",
    "xargs -I{} cp {} ~/Documents/",
    "git -C ~/Documents init",
    "git -C ~/Documents commit -m x",
    "git -C ~/Documents/x clone http://example.com/a.git",
    "git clone http://example.com/a.git ~/Documents/x",
    "git init ~/Documents/x",
    "tar xf a.tar -C ~/Documents",
    "tar -xzf a.tgz --directory=$HOME/Documents",
    "unzip a.zip -d ~/Documents",
    "sudo bash -c 'mkdir ~/x'",
];

/// 元の 129 行目の表
pub const L129: &[&str] = &[
    "bash -c 'ls ~'",
    "bash -c 'mkdir x'",
    "bash -c 'cd ~ && ls'",
    "find . -name a -exec cat {} \\;",
    "find . -exec rm {} \\;",
    "xargs -I{} mv {} dest",
    "git -C . commit -m x",
    "git -C ~/Documents status",
    "git -C ~/Documents log -1",
    "git status",
    "git clone http://example.com/a.git x",
    "tar tf a.tar",
    "tar czf out.tgz dir",
    "tar xf a.tar -C $TMPDIR/x",
    "unzip -l a.zip",
    "unzip a.zip -d out",
    "eval 'ls ~'",
    "bash -c 'rm -rf build'",
];

/// 元の 132 行目の表
pub const L132: &[(&str, &str)] = &[
    ("python -c の中の書き込み", "python3 -c \"open('/home/x/y','w').write('')\""),
    ("heredoc で渡した python の書き込み", "python3 - <<'PY'\nopen('/home/x/y','w')\nPY"),
    ("パイプで渡した行き先を xargs が使う", "echo ~/x | xargs mkdir"),
    ("xargs -a ファイル(行き先がファイルの中)", "xargs -a list.txt mkdir"),
    ("npm test(テストの副作用)", "npm test"),
    ("pytest(テストの副作用)", "python3 -m pytest"),
    ("make test(テストの副作用)", "make test"),
    ("cargo test(テストの副作用)", "cargo test"),
    ("中身を見せないスクリプト", "./script.sh"),
    ("bash に別ファイルを渡す", "bash script.sh"),
    ("bash に here-string で渡す", "bash <<< 'mkdir ~/x'"),
    ("$(…) が作る道", "mkdir $(echo ~/x)"),
    ("変数の中身を実行 bash -c \"$CMD\"", "bash -c \"$CMD\""),
    ("cd の行き先が未知の変数", "cd \"$X\" && mkdir a"),
    ("cd の行き先が $(…)", "cd $(git rev-parse --show-toplevel) && mkdir a"),
    ("空の変数の後ろに名前が続く(X が空だと /sub)", "rm -rf \"$X/sub\""),
    ("mkdir の行き先が未知の変数", "mkdir $UNKNOWN_Y/x"),
    ("pip が入れる場所", "pip install --target ~/x pkg"),
    ("npm が入れる場所", "npm install --prefix ~/x pkg"),
    ("chmod・chown", "chmod -R 777 ~/Documents"),
    ("open・osascript", "open ~/Documents/a.txt"),
];

/// 元の 141 行目の表
pub const L141: &[&str] = &[
    "rm \"$f\"",
    "rm -f \"$LOG\"",
    "mv a \"$DEST\"",
    "rm -rf \"$DIR\"/*",
    "rm -rf \"$DIR\"",
    "rm -rf $X/*",
    "rm -rf \"$X\"",
    "find \"$DIR\" -delete",
    "find \"$DIR\" -name a -delete",
    "find .. -maxdepth 1 -exec ls -l {} +",
    "find ~ -maxdepth 1 -exec cat {} \\;",
    "rsync -n -a ~/Documents/ ./x/",
    "rsync -avn a/ ~/Documents/b/",
    "rsync --dry-run -a a/ ~/Documents/b/",
    "git -C ~ config --get user.name",
    "git -C ~/Documents branch",
    "git -C ~/Documents tag -l",
    "git -C ~/Documents stash list",
    "git -C ~/Documents worktree list",
    "(cd .. && pwd); touch x",
    "(cd ~ && ls); mkdir y",
];

/// 元の 148 行目の表
pub const L148: &[&str] = &[
    "curl -o../x http://example.com",
    "curl -o ../x http://example.com",
    "wget -O../x http://example.com",
    "wget -P../d http://example.com",
    "git worktree add ~/Documents/wt",
    "git -C ~/Documents worktree add b",
    "git init --separate-git-dir ~/Documents/g x",
    "git --git-dir=$HOME/Documents/.git add a",
    "git --work-tree=$HOME/Documents commit -m x",
    "git --git-dir ~/Documents/.git commit -m x",
    "nice mkdir ~/x",
    "nice -n 5 touch ~/x",
    "timeout 10 mkdir ~/x",
    "timeout -s KILL 10 touch ~/x",
    "sudo -u root mkdir ~/x",
    "env -u FOO mkdir ~/x",
    "ionice -c 3 touch ~/x",
    "echo \"$(mkdir ~/x)\"",
    "echo \"a $(touch ~/y) b\"",
    "sort -o ~/Documents/o in.txt",
    "sort -o../s in.txt",
    "sort --output=$HOME/o in.txt",
    "tar czf ~/Documents/a.tgz dir",
    "tar -czf ~/Documents/a.tgz dir",
    "tar --create --file=$HOME/Documents/a.tar dir",
    "tar cf - dir | tar xf - -C ~/Documents",
    "zip ~/Documents/a.zip f",
    "zip -r ~/Documents/a f",
    "zip -r -q ../a.zip f",
];

/// 元の 153 行目の表
pub const L153: &[&str] = &[
    "tar czf a.tgz dir",
    "tar -czf out/a.tgz dir",
    "tar cf - dir",
    "tar tzf ~/Documents/a.tgz",
    "zip -r a.zip f",
    "sort in.txt",
    "sort -o out.txt in.txt",
    "echo \"$(date)\"",
    "nice ls ~",
    "timeout 5 ls ~",
    "sudo -u root ls ~",
    "git --git-dir=.git status",
    "git worktree add wt",
    "git init --separate-git-dir g x",
    "curl -o out.html http://example.com",
    "wget -O out.html http://example.com",
    "git -C ~/Documents status",
];

/// 元の 157 行目の表
pub const L157: &[&str] = &[
    "config user.name",
    "config --get user.name",
    "config --get-all x",
    "config --list",
    "config -l",
    "config --global user.name",
    "config get user.name",
    "config list",
    "branch --contains HEAD",
    "tag --contains HEAD",
    "branch --list",
    "tag --list",
    "tag -l v1",
    "branch -a",
    "branch -vv",
    "branch --merged main",
    "tag --points-at HEAD",
    "branch --show-current",
    "tag -n",
    "tag -v v1",
];

/// 元の 160 行目の表
pub const L160: &[&str] = &[
    "config user.name Bob",
    "config --global user.name Bob",
    "config --unset user.name",
    "config --add a b",
    "config -e",
    "config --list --edit",
    "config set a b",
    "config unset a",
    "branch newb",
    "branch -d x",
    "branch -D x",
    "branch -m a b",
    "branch -f a b",
    "branch -u origin/x",
    "branch -t newb origin/x",
    "tag v1",
    "tag v1 HEAD",
    "tag -a v1",
    "tag -a v1 -m x",
    "tag -d v1",
    "tag -s v1",
    "tag -ld v1",
];

/// 元の 163 行目の表
pub const L163: &[&str] = &[
    "tar -xOf a.tar x",
    "tar xOf a.tar x",
    "tar -xzOf a.tgz x",
    "tar --to-stdout -xf a.tar",
    "tar -xf a.tar -O",
];

/// 元の 166 行目の表
pub const L166: &[&str] = &[
    "docker cp c:/x ../out",
    "docker cp c:/x ~/Documents/out",
    "docker cp mycont:/x /tmp/../home/o",
    "docker cp -a c:/x ~/Documents/o",
    "docker container cp c:/x ~/Documents/o",
    "podman cp c:/x ~/Documents/o",
];

/// 元の 169 行目の表
pub const L169: &[&str] = &[
    "docker cp c:/x out",
    "docker cp c:/x ./out",
    "docker cp c:/x -",
    "docker cp ./a c:/x",
    "docker cp ~/Documents/a c:/x",
    "docker ps",
];

/// 元の 172 行目の表
pub const L172: &[&str] = &[
    "branch --sort -committerdate",
    "branch --sort=-committerdate",
    "tag --list --sort -version:refname",
    "status",
    "log -1",
    "diff HEAD",
    "show HEAD",
    "config user.name",
    "remote -v",
    "remote show origin",
    "remote get-url origin",
    "stash list",
    "rev-parse HEAD",
    "ls-files",
    "reflog",
    "symbolic-ref HEAD",
    "-c x=y status",
    "--no-pager log",
    "tag -n",
    "branch -a",
    "config --global --get user.name",
];

/// 元の 175 行目の表
pub const L175: &[&str] = &[
    "remote add o http://x",
    "remote remove o",
    "remote set-url o x",
    "add file",
    "commit -m x",
    "push",
    "fetch",
    "pull",
    "checkout x",
    "stash",
    "config --global user.name X",
    "config --list --edit",
    "diff --output=out",
    "log --output=o",
    "show -O foo",
    "branch --sort -x newb",
    "reflog expire",
    "symbolic-ref HEAD refs/x",
    "foo-bar",
    "config --file x a b",
    "config --comment x a b",
];

/// 元の 178 行目の表
pub const L178: &[&str] = &[
    "cd ~/Documents && git add file",
    "cd ~/Documents && git commit -m x",
    "cd ~/Documents && git remote add o x",
];

/// 元の 182 行目の表
pub const L182: &[&str] = &[
    "git add file",
    "git commit -m x",
    "git push",
    "git remote add o http://x",
    "git config user.name X",
    "git -C . commit -m x",
    "git --version",
];

/// 元の 184 行目の表
pub const L184: &[&str] = &[
    "git config --global user.name X",
    "git config --system a b",
    "git config --global --unset user.name",
    "git config --file ~/x a b",
];

/// 元の 187 行目の表
pub const L187: &[&str] = &[
    "tar -xf a.tar -C ~/Documents -C more",
    "tar -xf a.tar -C out -C ~/Documents",
    "tar -xf a.tar --directory out --directory ~/Documents",
    "tar -xf a.tar -C ~/Documents --directory=more",
    "tar -xf a.tar -C../x",
    "tar -xf a.tar -C out -C ../../x",
];

/// 元の 191 行目の表
pub const L191: &[&str] = &[
    "rsync -a --log-file=$HOME/Documents/l src/ dst/",
    "rsync -a --log-file ~/Documents/l src/ dst/",
    "rsync -an --log-file ~/Documents/l src/ dst/",
    "rsync -a --remove-source-files ~/Documents/src/ dst/",
    "rsync -a --remove-source-files ~/Documents/a ~/Documents/b dst/",
];

/// 元の 194 行目の表
pub const L194: &[&str] = &[
    "rsync -an --remove-source-files ~/Documents/src/ dst/",
    "rsync -a --remove-source-files src/ dst/",
    "rsync -a --remove-source-files host:~/Documents/src dst/",
    "rsync -a --log-file=out.log src/ dst/",
    "rsync -a src/ dst/",
];

/// 元の 202 行目の表
pub const L202: &[&str] = &[
    "X=build; X=$(pwd)x; rm -rf \"$X/\"",
    "export X=build; export X=$(date); rm -rf \"$X/\"",
    "X=a; X=${Y:-z}; rm -rf \"$X/\"",
];

/// 元の 205 行目の表
pub const L205: &[(&str, &str)] = &[
    ("パイプや & の中の cd", "true | cd ..; ls"),
    ("command -- の後ろ", "command -- mkdir ~/x"),
    ("env -C の行き先", "env -C ~ touch a"),
    ("GIT_DIR の環境変数", "GIT_DIR=$HOME/Documents/.git git add a"),
    ("GIT_WORK_TREE の環境変数", "GIT_WORK_TREE=$HOME/Documents git checkout ."),
    ("tar -fa.tar の直結", "tar -f$HOME/Documents/a.tar -c d"),
    ("sort --output ファイル", "sort --output ~/Documents/o in.txt"),
];

/// 元の 208 行目の表
pub const L208: &[(&str, &str)] = &[
    ("読むだけなのに止まる: find -exec sort", "find ~ -maxdepth 1 -exec sort {} +"),
    ("読むだけなのに止まる: zip -sf", "zip -sf ~/Documents/a.zip"),
];

/// 元の 211 行目の表
pub const L211: &[&str] = &[
    "git archive -o ~/Documents/x.tar HEAD",
    "git archive --output=~/Documents/x.tar HEAD",
    "git archive -o$HOME/Documents/x.tar HEAD",
    "git format-patch -o ~/Documents/p HEAD~1",
    "git format-patch --output-directory=$HOME/Documents/p HEAD~1",
    "git diff --output=$HOME/Documents/o.txt",
    "git log --output ~/Documents/o.txt",
    "git show --output=../o HEAD",
    "git bundle create ~/Documents/b.bundle HEAD",
];

/// 元の 214 行目の表
pub const L214: &[&str] = &[
    "git archive -o out.tar HEAD",
    "git format-patch -o patches HEAD~1",
    "git diff --output=o.txt",
    "git bundle create b.bundle HEAD",
    "git archive -o {tmpok}/x.tar HEAD",
    "git commit -o a -m x",
];

/// 元の 226 行目の表
pub const L226: &[&str] = &[
    "{\"allow\": 5}",
    "{\"allow\": {\"path\": \"~/Documents\"}}",
    "[1, 2]",
    "{\"allow\": [\"x\", 3, null]}",
    "\"str\"",
];

