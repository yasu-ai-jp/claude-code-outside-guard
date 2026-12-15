# outside_guard — Claude Code に「プロジェクトの外」を触らせないフック

[English](README.md)

Claude Code がプロジェクトの外へ書き込もうとしたら、実行の直前に止めるフックです。作る・書き換える・移す・消すが対象です。

Rust 製です。実行時の依存はなく(Python などを入れる必要はありません)、単一のバイナリで動き、起動が速いです。

### ダウンロード

各 [Release](https://github.com/yasu-ai-jp/claude-code-outside-guard/releases) を公開すると、次のビルド済みバイナリが付きます。

| 環境 | ファイル |
|---|---|
| macOS(Apple シリコン) | `outside_guard-macos-arm64` |
| macOS(Intel) | `outside_guard-macos-x86_64` |
| Linux(x86_64・静的) | `outside_guard-linux-x86_64` |
| Windows(x86_64) | `outside_guard-windows-x86_64.exe`(試しに落とすだけの物です。Windows でのフックの設定は対応外です。[止められないこと](#止められないこと正直に書きます)を見てください) |

今のプロジェクトへ入れる 1 行です(macOS と Linux。プロジェクトの根で実行。自分の環境のファイルを選びます)。

```sh
# macOS(Apple シリコン)
t=; d=.claude/hooks; [ ! -L .claude ] && [ ! -L "$d" ] && mkdir -p "$d" && [ ! -L .claude ] && [ ! -L "$d" ] && [ ! -d "$d/outside_guard" ] && t=$(mktemp "$d/.outside_guard.XXXXXX") && curl -fsSL https://github.com/yasu-ai-jp/claude-code-outside-guard/releases/latest/download/outside_guard-macos-arm64 -o "$t" && chmod 755 "$t" && mv -f "$t" "$d/outside_guard" || { [ -n "$t" ] && rm -f "$t"; false; }
# macOS(Intel)
t=; d=.claude/hooks; [ ! -L .claude ] && [ ! -L "$d" ] && mkdir -p "$d" && [ ! -L .claude ] && [ ! -L "$d" ] && [ ! -d "$d/outside_guard" ] && t=$(mktemp "$d/.outside_guard.XXXXXX") && curl -fsSL https://github.com/yasu-ai-jp/claude-code-outside-guard/releases/latest/download/outside_guard-macos-x86_64 -o "$t" && chmod 755 "$t" && mv -f "$t" "$d/outside_guard" || { [ -n "$t" ] && rm -f "$t"; false; }
# Linux(x86_64)
t=; d=.claude/hooks; [ ! -L .claude ] && [ ! -L "$d" ] && mkdir -p "$d" && [ ! -L .claude ] && [ ! -L "$d" ] && [ ! -d "$d/outside_guard" ] && t=$(mktemp "$d/.outside_guard.XXXXXX") && curl -fsSL https://github.com/yasu-ai-jp/claude-code-outside-guard/releases/latest/download/outside_guard-linux-x86_64 -o "$t" && chmod 755 "$t" && mv -f "$t" "$d/outside_guard" || { [ -n "$t" ] && rm -f "$t"; false; }
```
置き場の隣に新しい一時の名前で作ってから名前を替えるので、落とすのに失敗しても今の版は残り、決まった一時の名前は使わず、`mv` は置き場のリンクを辿らずに名前ごと置き換えます。`.claude`・`.claude/hooks`・最後の `outside_guard` の名前がフォルダへのリンクのときは、何かを作る前に確かめて実行を断ります。

```powershell
# Windows(PowerShell):落とすだけ(試す用)。フックとして設定するのは macOS と Linux です(入れ方を見てください)
$d="$env:LOCALAPPDATA\outside_guard"; New-Item -ItemType Directory -Force $d -ErrorAction Stop | Out-Null; $t=Join-Path $d ("outside_guard." + [guid]::NewGuid() + ".tmp"); try { Invoke-WebRequest https://github.com/yasu-ai-jp/claude-code-outside-guard/releases/latest/download/outside_guard-windows-x86_64.exe -UseBasicParsing -OutFile $t -ErrorAction Stop; if (Test-Path -LiteralPath (Join-Path $d "outside_guard.exe") -PathType Container) { throw "outside_guard.exe is a folder" }; Move-Item -LiteralPath $t -Destination (Join-Path $d "outside_guard.exe") -Force -ErrorAction Stop } finally { Remove-Item -LiteralPath $t -ErrorAction SilentlyContinue }
```
Windows では `%LOCALAPPDATA%\outside_guard\outside_guard.exe` に置かれます。フルパスで動かしてください。

確かめるのは、プロジェクトの根から `.claude/hooks/outside_guard --selftest`(macOS と Linux)。`settings.json` の hook の `command` もフルパスなので、`PATH` に入れる必要はありません([入れ方](#入れ方))。

そのあと、macOS と Linux では `.claude/settings.json` にフックを足します([入れ方](#入れ方))。

![demo](assets/demo.gif)

上の画面は、`--check` で実際にフックを動かした出力です(パスは例)。この道具の前の Python 版で録った画面で、Rust 版も同じ文面を出します。

## なぜ要るか
Claude Code はプロジェクトのフォルダで働きますが、`rm -rf ~/Documents/old` や `mkdir ../x` のような 1 行のコマンドで、外のファイルにも手が届きます。`outside_guard` は、Write・Edit・Bash の呼び出しを実行の前に読み、プロジェクトの外へ書き込む物を止めます。Claude には短い理由が返り、プロジェクトの中でやり直すか、先にあなたへ許可を求めます。

- Rust のバイナリ 1 本で動き、入れておく実行環境はありません(Python は要りません)。通信はしません
- 対応は macOS と Linux です(WSL なら Linux として動きます)。Windows については[止められないこと](#止められないこと正直に書きます)を見てください
- うっかりを減らす柵で、守りの境界ではありません。限界は下に全部書いています

## すぐ試す
1. `outside_guard` のバイナリを `<プロジェクト>/.claude/hooks/` に置く([ダウンロード](#ダウンロード)、または[自分でビルド](#ソースからビルド))
2. [入れ方](#入れ方)の PreToolUse の hook を `.claude/settings.json` に足す
3. `.claude/hooks/outside_guard --selftest` を打つ(macOS と Linux)

Claude を使わずに 1 つのコマンドだけ試すなら:`.claude/hooks/outside_guard --check "mkdir ~/x"`(終了コード 2 なら止めています)。

## 止まるとこうなります
Claude が `rm -rf ~/Documents/old` や、プロジェクトの根で `mkdir ../x` を打とうとしたとします。コマンドは実行されず、次の理由が Claude に返ります(英日併記の原文のまま。パスは例)。

```
Blocked / 止めました: outside the project / プロジェクトの外を触ろうとしています (rm: /home/you/Documents/old)
Rule: the AI may not create or change files outside this project; each outside path needs the owner's explicit permission. / 決まり: AI はこのプロジェクトの外にファイルやフォルダを作らない・変えない。外は1件ごとに持ち主の許可が要ります。
To allow it: ask the owner, then have them add path / approval / date to .claude/outside_guard_permit.json (the allow list cannot be overridden by environment variables). Or keep the work inside the project or /tmp. / 通すには: 持ち主に許可を取り、.claude/outside_guard_permit.json に path・approval・date を書いてもらってください(許可の一覧は環境変数で上書きできません)。プロジェクトの中か /tmp で済む形にできるなら、そちらへ。
```

`mkdir ../x` なら、1 行目の括弧の中は `(mkdir: /home/you/projects/x)` です。これを受けて Claude は、プロジェクトの中か `/tmp` で済ませるか、あなたに許可を求めるかに切り替えます。止めた操作は `.claude/outside_guard/blocked.jsonl` に記録されます(記録先に書き込めるとき)。

## しくみ
PreToolUse のフックです。ツールが動く前に呼び出しを読み、プロジェクトのフォルダの外で、ファイルやフォルダを作る・書く・移す・消す物かを判定します。止めるときは、理由を標準エラーに書いて終了コード 2 で終了。この理由が Claude 側に返ります。

### 見る形
主に見る形です(例です。あらゆる書き方を止める約束ではありません)。

| 種類 | 形 |
|---|---|
| ファイルの道具 | Write・Edit・MultiEdit・NotebookEdit の書き込み先 |
| 基本のシェルのコマンド | `mkdir touch cp mv rm rmdir ln tee install rsync ditto sed -i`、`find -delete/-exec`、`sort -o`、リダイレクト `> >> >|` の先 |
| `rsync` の追加 | `--log-file` の先と、`--remove-source-files` のコピー元、`--backup-dir`・`--partial-dir`・`--temp-dir`(`-T`)の先。相対の道は書き先から数え、`--temp-dir` は今の場所からも数えます。`-T値` の直結も見ます |
| `dd` | `of=` の先(解決できる出力先だけ。`of=~/…` は見ません) |
| `find` の書き出し | `-fprint`・`-fprint0`・`-fprintf`・`-fls` の先(GNU の find の書き方。macOS の find にはありません) |
| 書庫 | `tar c`(書庫の書き出し先)、`tar x`(`-C` は何回出ても全部見ます。標準出力へ出すだけの `-O` は除く)、`zip`、`unzip`(一覧・試し・標準出力・コメントの表示 `-l -v -t -p -z -Z` は除く) |
| 取得とコピー | `curl -o`、`wget -O`、`docker cp <コンテナ>:<道> <ホストの道>` |
| git | `git worktree add`/`git clone`・`git init`(`-C` ではなく、作る保存先で判定します)/`-C`(や `cd`)で外を指すその他の `git`(読むだけの一覧に当たる物だけ通します:`status`・`log`・`diff`・`show`・`config` の読み取り・`branch`/`tag` の一覧など。一覧に無いサブコマンドも止めます)/`git config --global/--system` の書き込みは `-C` が無くても止めます |

展開して見る物:`~`、`$HOME`、同じコマンドの中の `VAR=値`、`cd` で外へ出たあとの相対パス、`bash -c '…'`・`eval`・`find -exec …`・`xargs …` の中身。

### いつも通す物
- 読むだけのコマンド(`ls cat grep find …`)
- プロジェクトの中
- `/tmp`・`/private/tmp`・`/private/var/folders`、起動したときの `TMPDIR` が指すパスとその下、`/dev`、`~/.claude`

注意が 2 つあります。
- `git status` は、条件によって `.git/index` を更新することがあります(git 自身の性質で、ほかの場所にファイルを作る物ではないので、読むだけとして扱います)
- フックは、`TMPDIR` が指すフォルダが一時のフォルダかどうかを見分けません。`TMPDIR` には専用の一時ディレクトリを指定してください

## 何を触るか
- 読む: `.claude/outside_guard_permit.json`(許可の一覧。無ければ空として扱います)
- 書く: `.claude/outside_guard/blocked.jsonl`(止めた記録。判定できずに通した呼び出しと、フック内部の例外で通した物も残ります)だけです。`--selftest` の試験のデータは一時フォルダに作られます。通信はしません。ほかのファイルは変えません
- 記録は、記録先に書き込めて、しかもプロジェクトの中にあるときだけ残ります(`.claude/outside_guard/` が外を指すシンボリックリンクのとき、記録のファイルの名前そのものがシンボリックリンクのとき(行き先がプロジェクトの中でも)、記録のファイルにハードリンクがあるときは、記録を書きません)。この確認は記録を開く直前に1回するだけで、同じ瞬間にリンクを差し替えられる場合までは守れません。ハードリンクの確認は Windows では働きません。新しく作る記録は Unix の権限 0600(持ち主だけ。macOS では ACL でほかの人が読めることがあります。下の「止められないこと」を見てください)で作り、前からある記録が広い権限なら、書く前に 0600 に直します(直せなければ何も書きません)。コマンドの文が入りうるので、人に見せないでください。書き込めなくても、止める・通すの判定は変わりません
- 記録にはパスやコマンドの文がそのまま入ることがあります。`.claude/outside_guard/` はコミットしないでください。`.gitignore` に `.claude/outside_guard/` の 1 行を足すのが手軽です
- 判定できない入力と、フック自身の故障は 止めずに通し、同じ記録に `allowed (undecidable)`・`crashed (allowed)` と残します(フックの故障で作業を止めないため)。記録に残るのは「変数の中身が分からず行き先が読めない」「引用符が閉じていない」「`Write` などに書き込み先が無い」など、読めなかった入力です。`python3 -c`・`npm test` のように、そもそも中身を見ない形は記録にも残りません。判定を始める前の失敗は記録に残りません。自分のファイルの場所が分からない・ホームを解けない・標準入力が UTF-8 でないときは、標準エラーに1行出して終了コード 1 で終わります。Claude Code はこれを止めないエラーとして扱うので、呼び出しは進みます。

## 入れ方
以下は macOS と Linux の手順です。Windows(PowerShell を含む)でのフックの設定は対応外です。

1. フォルダが無ければ作ってから(`mkdir -p <プロジェクト>/.claude/hooks`)、本体の `outside_guard` を、プロジェクトの `.claude/hooks/` に置きます(`.claude/hooks/` の 2 つ上がプロジェクトの根になります。バイナリは自分の置き場所から根を決めるので、必ずここに置いてください)。Windows ではファイル名は `outside_guard.exe` です。`~/.cargo/bin`(`cargo install` が置く場所)のまま使わないでください。ホームがプロジェクトの根になってしまいます。
2. `.claude/settings.json` に足します。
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
3. 動くか確かめます(1 行。macOS と Linux)。
```
.claude/hooks/outside_guard --selftest
```

`--check "mkdir ~/x"` で、あるコマンドを止めるかだけを試せます(終了コード 2 なら止めています。止めたとき・判定できなかったときは、これも `blocked.jsonl` に記録を書きます。ふつうに通したときは書きません)。

### ソースからビルド
```
git clone https://github.com/yasu-ai-jp/claude-code-outside-guard.git
cd claude-code-outside-guard
cargo build --release
t=; p=/path/to/project; d="$p/.claude/hooks"; [ ! -L "$p/.claude" ] && [ ! -L "$d" ] && mkdir -p "$d" && [ ! -L "$p/.claude" ] && [ ! -L "$d" ] && [ ! -d "$d/outside_guard" ] && t=$(mktemp "$d/.outside_guard.XXXXXX") && cp target/release/outside_guard "$t" && chmod 755 "$t" && mv -f "$t" "$d/outside_guard" || { [ -n "$t" ] && rm -f "$t"; false; }
```
macOS と Linux では、`cargo test` は `--selftest` と同じ 519 項目を走らせます(共通の試験は Windows ではビルドしません)。(`cargo install --git https://github.com/yasu-ai-jp/claude-code-outside-guard` でもビルドできますが、できた物を `~/.cargo/bin` から `<プロジェクト>/.claude/hooks/` へ写す必要があります。)

## プロジェクトの外のパスを許す(持ち主が決めたときだけ)
`outside_guard_permit.example.json`(中身は空の一覧 `{"allow": []}`)を `.claude/outside_guard_permit.json` に写し、持ち主が許可したパスだけを下の書式で足します。
```json
{"allow": [{"path": "/home/you/projects/other", "approval": "持ち主が許可した原文", "date": "2026-01-01", "expires": "2026-01-01T23:59:59"}]}
```
`date` と `expires` は、持ち主が許可した日と期限に置き換えてください。

| 欄 | 決まり |
|---|---|
| `path` | 絶対パスか `~/` で始まるパスで書きます(相対パスは無視します)。そのフォルダの下も全部含みます。ホームそのもの・ホームの1つ上(`/home` など。深さに関係なく)・`/` など広すぎるパスは無効です(実パスにして 3 階層より浅いパスは、`/opt/example` のようなホームの外の物も無効です) |
| `approval` | 空なら無効 |
| `date`・`expires` | どちらか一方は要ります。`expires` を省くと `date` の日の終わりまで有効です。`expires` を過ぎたら通しません |

`expires` はタイムゾーンを付けない現地時刻で書き、Python 3.10 の `datetime.fromisoformat` と同じ形(読める書き方も同じ)で読みます(`YYYY-MM-DDTHH:MM:SS` で書いてください。`T` の代わりに空白でも読めます。`2026-01-01` のように日付だけだと、その日の終わりではなく始まりの 0 時になります。`Z` や `+09:00` を付けると無効として扱います)。小数秒はちょうど 3 桁か 6 桁で、Python 3.11 以降だけが読む書き方(1 桁など)はここでは無効です。Python 版から移すときは、そうした `expires` を `YYYY-MM-DDTHH:MM:SS` に書き直してください。

許可の一覧は環境変数で上書きできません(起動したときの `TMPDIR` が指すパスとその下は通ります。そのほかの抜け道は作っていません)。

## 外し方
Windows で試しに落としたときは、フォルダ `%LOCALAPPDATA%\outside_guard` を消します。フックについては、`.claude/settings.json` から上の hook を消し、`.claude/hooks/outside_guard`(Windows は `outside_guard.exe`)・`.claude/outside_guard_permit.json`・`.claude/outside_guard/` を消します。ほかに残るものはありません。

## 止められないこと(正直に書きます)
この道具はコマンドの文を読んで判定する柵で、あらゆる書き方を網羅する物ではありません。シェルの動きを全部理解しているわけでもありません。次の形は止められません(`--selftest` は、限界の一部を `GAP` として出します)。

短く言うと:別のプログラムの中で書く物、文から行き先を解けないパス、いくつかのオプションの書き方は通ります。読むだけの形の一部と Windows 形のパスは止まります。全部は次のとおりです。

- 失敗した `cd`: すべての `cd` が成功する前提で判定します。行き先のフォルダが無いとシェルは元の場所のままなので、そのあと(`;` のあと)の相対パスの書き込みは元の場所に入ります。見ている形は 1 つだけです。コマンドがプロジェクトの外から始まり、その最初の `cd` でそこを離れるとき、あとの相対パスの書き込みは新しい場所と元の場所の両方で判定します(外のフォルダから `cd /プロジェクト && touch f` と書くと、`&&` なら止まるはずでも止めます。プロジェクトの中から実行してください)。プロジェクトの中から始まるコマンドや、`cd` を重ねた途中で失敗する形は見ません。`cd` と書き込みは `&&` でつなぎ、フォルダが有ることを確かめてください
- 記録の権限: macOS では ACL で、権限が 0600 でもほかの人が記録を読めることがあります。記録にはコマンドの文が入りえます。`.claude/outside_guard/` は自分だけが読める場所に置いてください(Python 版も同じ限界です)。0600 は気休めで、保証ではありません
- `-delete`・`-exec` と一緒の `find -files0-from ファイル`: 起点のフォルダは、フックが動くときにそのファイルが読める普通のファイルなら中の一覧(NUL 区切り)を読んで、1 つずつ判定します。そのとき読めない一覧(同じコマンドの前の部分で作る・無い・標準入力の `-`)は、起点が分からないので止めます
- 中身が見えない形: `python3 -c`・heredoc の python、`npm test`・`pytest`・`make`・`./script.sh`・`bash script.sh`(中で何を書くか)、`$(…)` が作る道、`cd "$X"` の行き先が分からない変数、`pip/npm install --target/--prefix`、`chmod/chown`、`open`、`sed` の `w`、`perl -pi`、`awk` の中のリダイレクト、`truncate`・`shred`、`curl … | bash`、`ssh`・`scp`、`cd -` と `$OLDPWD`、`dd of=~/…`(チルダの出力先)、`docker run -v` のマウントと `docker -H h cp …`(`cp` の前にオプションが付く形)。`xargs` は、コマンド行に見えている引数までしか見ません(標準入力から来る引数は見えません)
- `rsync --remove-source-files` の元が別の機械(`host:パス`)のとき: 別の機械の上なので見ません(`ssh`・`scp` と同じ)。手元の元は見ます
- ワイルドカードと深い入れ子: パスの `*`・`?` は書かれたまま判定し、展開した後のファイルごとには見ません。プロジェクトの中の形が外を指すリンクに当たる場合(例:`rm -rf lin*/x`)は通ります。`bash -c`・`eval` の文字列として読み直す中身は 4 段の入れ子まで見て、それより深い物は見ません(`find -exec` と `xargs` はこの段数に数えず、それより先も見ます)
- 書き先のフォルダの中のリンク: `cp a d`(`cp -t d a` も)で `d` が今あるフォルダのとき、`cp` が実際に書く `d/a` も見るので、`d/a` が外を指すリンクなら止めます。見るのは `cp` だけ・ワイルドカードを含まない元の名前だけ・その 1 段だけです(コピーするフォルダのもっと奥のファイルは見ません)。`mv`・`install`・`rsync` は、ふつうリンクを通して書かずにリンクごと置き換えるので、この見方はしません
- `cp`・`mv`・`ln`・`install` の `--target-directory`(GNU 形のオプション。フックがどう読むかの話で、お使いの OS のコマンドがそのオプションを受け付けるかとは別です): `--target-directory=外` と `--target-directory 外`(略した `--target=` や `-t外` も)は、外が許可されていない場所なら止めます(`/tmp` など、上の許可の場所は通ります)。行き先が `$(…)` や中身の分からない変数(`--target-directory="$DEST"`)のときは通ります。`--target-directory=~/x` の `~` は、シェルの設定(zsh の `MAGIC_EQUAL_SUBST` など)によってホームに展開されるので、ホームとして止めます。展開しない設定では、プロジェクトの中の `~` という名のフォルダへのコピーも止まります(止めすぎ)
- 止めすぎる形と、すり抜ける形: 読むだけの形の一部(`find -exec sort`・`zip -sf`・`git -C 外 diff -O ファイル` など)は **止まります**(止める側に倒しています)。パイプや `&` の中の `cd` も、後ろに続く「プロジェクトの中への相対パスの書き込み」を止めてしまいます。逆に、`command --`、`env -C`、`GIT_DIR`・`GIT_WORK_TREE` の環境変数、オプションの別の書き方(`tar -fa.tar`・空白で区切った `sort --output ファイル`。`--output=ファイル` は止まります)は見分けられず **通ります**
- 空の変数: 空なら `/` になるとはっきりしている形(`rm -rf "$X/"`、`unset X` のあとの `$X/`)だけを止めます。`rm "$f"`・`rm -rf "$DIR"/*`・`mv a "$DEST"`・`find "$DIR" -delete` のように変数を 1 つ使うだけの形で、変数の値を解決できないときは、よく使う書き方なので **通して記録だけ** 残します(変数が空だったときの事故は防げません)。同じコマンドの中で値が分かる形(`f=~/x; rm "$f"`)は止まります
- 変数の代入は完全には追いません。`FOO=1 cmd` の一時代入、同じ行の複数の代入の順、`for` の変数、`PATH=… cmd` の前置きは正しく扱えず、止めすぎたり(`for d in a b; do rm -rf "$d/"; done`)、通してしまったり(`PATH=… cmd` で外へ書く)します
- **許可の一覧もフック自身もプロジェクトの中にある**ので、Claude 自身が書き換えられます。`.claude/settings.json` の permissions に、この 2 ファイルへの Edit/Write を拒否する設定を足すことを勧めます(書式は Claude Code の文書で確かめてください)。それでも Bash のリダイレクトで書き換えられる余地は残ります
- Windows のパス形(`C:\…`・`C:/…`・`\\?\…`・`\\server\…`)は中か外か判定できないので **止めます。Windows にそのまま入れると、プロジェクトの中への書き込みも止まります**(Windows 形のパスで書き込む場合)。Windows 用のバイナリは作りますが、対応は macOS と Linux です(WSL なら Linux として動きます。WSL では Linux 用を使います)。Windows 用のバイナリでは `--selftest` は使えません。Windows のジャンクション・8.3 短縮名がプロジェクトの中から外を指す形は、対象の外です
- 完全な防御ではありません。うっかりを減らすための柵で、悪意のある相手を止める道具ではありません

## どう確かめたか
- macOS と Linux では、`cargo test` と `outside_guard --selftest` は同じ 519 項目を走らせます。項目は、この道具の前の Python 版の試験を全部移した物です
- Rust 版を、その Python 版(3.10.7)と同じ入力で突き合わせました。試験の入力すべてと、ランダムに作った・変形したコマンド、ファイルパス、許可の一覧、壊れた JSON(合計 8,341 件。うち 2,341 件は試験の項目から、6,000 件は乱数の種 41 でランダムに作った・変形した入力。止める判定は 3,136 件。最後の実行は 2026-12-15、このリポジトリの版)で、終了コード・標準エラーの文・書かれた記録のファイルが一致しました。一致しなかったのは、次に挙げる違いと、1 種類の入力だけで、パスの中の `"\ud800"` のような対になっていないサロゲートの書き方です(Python 版は `UnicodeEncodeError` で落ちたと記録します。Rust 版にはその例外が無く、その文字を U+FFFD として扱います)
- Python 版との違い(わざとの物と、できない物):
  - `find -delete`・`-exec` で起点のフォルダを書かないとき(GNU の find は今の場所から始めます)は今の場所で判定し、先頭のオプション `-H -L -P -D <指定> -O<数字>` を飛ばしてから起点を探します。Python 版はどちらも見ていませんでした
  - `sed` の書き換え `-i` は、束ねた短いオプション(`-Ei`・`-ni`・`-i.bak`・`-ie`)、略した `--in…`、式が `-e`・`-f`・`--expression=…`・`--file=…` で渡される形も拾います。Python 版は一部を見落としていました
  - 許可の一覧で展開するのは `~` と `~/…` だけです。`~名前/…` は読めない項目として飛ばします(Python 版はホームの後ろに名前をつなげていました)
  - 新しく作る記録のファイルは権限 0600 で、前からある記録が広い権限なら書く前に 0600 に直します(直せなければ書きません)。Python 版は既定の権限でした
  - 記録のハードリンクと種類の確認は、実際に開いたファイルに対して行います。記録や許可の一覧の道が名前付きパイプなど普通のファイルでないときは開きません(Python 版はそこで待ち続けます)
  - `sed -l` は直後の `-i` を飲み込まず(macOS の `-l` は値を取りません)、macOS の `sed -I`(書き換え)も拾います。macOS 用のバイナリでは、`sed -i '' …`(macOS が要求する空の接尾辞)の `''` を接尾辞として読み、あとの式をファイルと取り違えません
  - シンボリックリンクの後の `..`(`mkdir link/../x`・`tar -C link -C ..`・`Write` の相対パス)は、OS と同じくリンクを解いたあとの場所に当てます(Python 版は先に `..` を畳んでいました)。シェルの `cd link/..` は、シェルと同じく文字の上の道をたどります
  - 記録のファイルの名前そのものがシンボリックリンクなら、行き先がプロジェクトの中でも辿りません(Python 版は行き先に追記しました。この版は macOS・Linux でリンクを辿らずに開きます)
  - `cp a d` で今あるフォルダに入れるときは `d/a` も見ます。`find -files0-from` の一覧は読みます(上の「止められないこと」)。外から始まって `cd` で離れたあとの相対パスの書き込みは、元の場所でも判定します
  - `HOME` もユーザー情報もホームのフォルダを返さないときは、エラー(終了コード 1)で止まります(Python 版は文字どおりの `~` のまま進みました)
  - 書き先のパス・コマンド・`cwd` に、内部で使う予約の 128 文字(U+10FF80〜U+10FFFF)が最初から入っているときは、通して `allowed (undecidable)` と記録します。書く本文(`content`・`old_string` など)にあるだけなら無視して、書き先は判定します
  - 自分のファイルの場所が分からないときは、プロジェクトのフォルダを推測せずに、エラー(終了コード 1)で止まります
  - UTF-8 でないファイル名やリンク先は、バイトのまま辿ります(そのために U+10FF80〜U+10FFFF の 128 文字を内部で使うので、パスの中の本物のその文字はバイトとして読みます)。標準入力が UTF-8 でないときと `--check` の引数が無いときは、終了コード 1 と短い文で終わります(Python 版はトレースバックを出します)
  - `--selftest` の一時フォルダは、絶対パスの `TMPDIR`・`TEMP`・`TMP`、なければ `/tmp` に持ち主だけの権限で作り、作れなければエラーで止まります
- 突き合わせと速さの測定のスクリプトはこのリポジトリに入っていないので、上の件数と時間は作者自身の測定で、ここからは再実行できません
- 速さ: フック 1 回(プロセスの起動から終了まで。止める判定になるコマンド)は、Rust 版が中央値で 12〜25 ミリ秒、Python 版が 59〜76 ミリ秒でした(各 300 回を 2 回。macOS 27・Apple シリコン・Python 3.10.7・ほかの作業が動いている状態)。お使いの環境では数字が変わります

## 質問・直しの依頼について
Issue は読みますが、直す約束はしません。PR も同じです。自由に fork してください。

## ライセンス
MIT。`LICENSE` を見てください。
