# outside_guard — Claude Code に「プロジェクトの外」を触らせないフック

[English](README.md)

Claude Code がプロジェクトの外へ書き込もうとしたら、実行の直前に止めるフックです。作る・書き換える・移す・消すが対象です。

![demo](assets/demo.gif)

上の画面は、`--check` で実際にフックを動かした出力です(パスは例)。

## なぜ要るか
Claude Code はプロジェクトのフォルダで働きますが、`rm -rf ~/Documents/old` や `mkdir ../x` のような 1 行のコマンドで、外のファイルにも手が届きます。`outside_guard` は、Write・Edit・Bash の呼び出しを実行の前に読み、プロジェクトの外へ書き込む物を止めます。Claude には短い理由が返り、プロジェクトの中でやり直すか、先にあなたへ許可を求めます。

- Python のファイル 1 本で、標準ライブラリだけで動きます(Python 3.7 以上。3.10・3.11 で確かめています)。通信はしません
- 対応は macOS と Linux です(WSL なら Linux として動きます)。Windows については[止められないこと](#止められないこと正直に書きます)を見てください
- うっかりを減らす柵で、守りの境界ではありません。限界は下に全部書いています

## すぐ試す
1. `outside_guard.py` と試験の `outside_guard_selftest.py` を `<プロジェクト>/.claude/hooks/` に写す(手順3には両方が要ります。フックそのものは `outside_guard.py` だけで動きます)
2. [入れ方](#入れ方)の PreToolUse の hook を `.claude/settings.json` に足す
3. `python3 .claude/hooks/outside_guard.py --selftest` を打つ

Claude を使わずに 1 つのコマンドだけ試すなら:`python3 .claude/hooks/outside_guard.py --check "mkdir ~/x"`(終了コード 2 なら止めています)。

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
- 書く: `.claude/outside_guard/blocked.jsonl`(止めた記録。判定できずに通した呼び出しと、フック内部の例外で通した物も残ります)だけです。`--selftest` の試験のデータは一時フォルダに作られます(`.claude/hooks/` に `__pycache__` ができることがあります)。通信はしません。ほかのファイルは変えません
- 記録は、記録先に書き込めて、しかもプロジェクトの中にあるときだけ残ります(`.claude/outside_guard/` や記録のファイルが外を指すシンボリックリンクのとき、記録のファイルにハードリンクがあるときは、記録を書きません)。書き込めなくても、止める・通すの判定は変わりません
- 記録にはパスやコマンドの文がそのまま入ることがあります。`.claude/outside_guard/` はコミットしないでください。`.gitignore` に `.claude/outside_guard/` の 1 行を足すのが手軽です
- 判定できない入力と、フック自身の故障は 止めずに通し、同じ記録に `allowed (undecidable)`・`crashed (allowed)` と残します(フックの故障で作業を止めないため)。記録に残るのは「変数の中身が分からず行き先が読めない」「引用符が閉じていない」「`Write` などに書き込み先が無い」など、読めなかった入力です。`python3 -c`・`npm test` のように、そもそも中身を見ない形は記録にも残りません

## 入れ方
1. 本体の `outside_guard.py` を、プロジェクトの `.claude/hooks/` に置きます(`.claude/hooks/` の 2 つ上がプロジェクトの根になります)。試験の `outside_guard_selftest.py` は任意ですが、3 の `--selftest` にはこれが要ります。同じ場所に置いてください(無いと `--selftest` は `ModuleNotFoundError` で落ちます)。
2. `.claude/settings.json` に足します。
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
3. 動くか確かめます(1 行)。
```
python3 .claude/hooks/outside_guard.py --selftest
```
同じ場所で `python3 outside_guard_selftest.py` と打っても同じ試験が走ります。本体だけで確かめるときは `python3 .claude/hooks/outside_guard.py --check "mkdir ~/x"` を使います(終了コード 2 なら止めています)。

`--check "mkdir ~/x"` で、あるコマンドを止めるかだけを試せます(止めたとき・判定できなかったときは、これも `blocked.jsonl` に記録を書きます。ふつうに通したときは書きません)。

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

`expires` はタイムゾーンを付けない現地時刻で書き、Python の `datetime.fromisoformat` で読みます(`YYYY-MM-DDTHH:MM:SS` で書いてください。`T` の代わりに空白でも読めます。`2026-01-01` のように日付だけだと、その日の終わりではなく始まりの 0 時になります。`Z` や `+09:00` を付けると無効として扱います)。

許可の一覧は環境変数で上書きできません(起動したときの `TMPDIR` が指すパスとその下は通ります。そのほかの抜け道は作っていません)。

## 外し方
`.claude/settings.json` から上の hook を消し、`.claude/hooks/outside_guard.py`・`.claude/hooks/outside_guard_selftest.py`・`.claude/hooks/__pycache__/outside_guard*.pyc`(ほかのフックが使っていなければ `__pycache__` ごと)・`.claude/outside_guard_permit.json`・`.claude/outside_guard/` を消します。ほかに残るものはありません。

## 止められないこと(正直に書きます)
この道具はコマンドの文を読んで判定する柵で、あらゆる書き方を網羅する物ではありません。シェルの動きを全部理解しているわけでもありません。次の形は止められません(`--selftest` は、限界の一部を `GAP` として出します)。

短く言うと:別のプログラムの中で書く物、文から行き先を解けないパス、いくつかのオプションの書き方は通ります。読むだけの形の一部と Windows 形のパスは止まります。全部は次のとおりです。

- 中身が見えない形: `python3 -c`・heredoc の python、`npm test`・`pytest`・`make`・`./script.sh`・`bash script.sh`(中で何を書くか)、`$(…)` が作る道、`cd "$X"` の行き先が分からない変数、`pip/npm install --target/--prefix`、`chmod/chown`、`open`、`sed` の `w`、`perl -pi`、`awk` の中のリダイレクト、`truncate`・`shred`、`curl … | bash`、`ssh`・`scp`、`cd -` と `$OLDPWD`、`dd of=~/…`(チルダの出力先)、`docker run -v` のマウントと `docker -H h cp …`(`cp` の前にオプションが付く形)。`xargs` は、コマンド行に見えている引数までしか見ません(標準入力から来る引数は見えません)
- `rsync --remove-source-files` の元が別の機械(`host:パス`)のとき: 別の機械の上なので見ません(`ssh`・`scp` と同じ)。手元の元は見ます
- ワイルドカードと深い入れ子: パスの `*`・`?` は書かれたまま判定し、展開した後のファイルごとには見ません。プロジェクトの中の形が外を指すリンクに当たる場合(例:`rm -rf lin*/x`)は通ります。`bash -c`・`eval` の文字列として読み直す中身は 4 段の入れ子まで見て、それより深い物は見ません(`find -exec` と `xargs` はこの段数に数えず、それより先も見ます)
- シンボリックリンクの後の `..`: リンクを解く前に `..` を畳んで判定するので、プロジェクトの中のリンクの後に `..` が続く形(例:`mkdir link/../x`・`tar -C link -C ..`)は、実際の行き先と別の場所を判定することがあります
- 書き先のフォルダの中のリンク: `cp a d` で `d/a` が外を指すリンクのとき、フックは `d` だけを見るので通り、リンクの先(外)が書き換わります。書き先のフォルダの中身までは調べません
- `cp`・`mv`・`ln`・`install` の `--target-directory`(GNU 形のオプション。フックがどう読むかの話で、お使いの OS のコマンドがそのオプションを受け付けるかとは別です): `--target-directory=外` と `--target-directory 外`(略した `--target=` や `-t外` も)は、外が許可されていない場所なら止めます(`/tmp` など、上の許可の場所は通ります)。行き先が `$(…)` や中身の分からない変数(`--target-directory="$DEST"`)のときは通ります。`--target-directory=~/x` の `~` は、シェルの設定(zsh の `MAGIC_EQUAL_SUBST` など)によってホームに展開されるので、ホームとして止めます。展開しない設定では、プロジェクトの中の `~` という名のフォルダへのコピーも止まります(止めすぎ)
- 止めすぎる形と、すり抜ける形: 読むだけの形の一部(`find -exec sort`・`zip -sf`・`git -C 外 diff -O ファイル` など)は **止まります**(止める側に倒しています)。パイプや `&` の中の `cd` も、後ろに続く「プロジェクトの中への相対パスの書き込み」を止めてしまいます。逆に、`command --`、`env -C`、`GIT_DIR`・`GIT_WORK_TREE` の環境変数、オプションの別の書き方(`tar -fa.tar`・空白で区切った `sort --output ファイル`。`--output=ファイル` は止まります)は見分けられず **通ります**
- 空の変数: 空なら `/` になるとはっきりしている形(`rm -rf "$X/"`、`unset X` のあとの `$X/`)だけを止めます。`rm "$f"`・`rm -rf "$DIR"/*`・`mv a "$DEST"`・`find "$DIR" -delete` のように変数を 1 つ使うだけの形で、変数の値を解決できないときは、よく使う書き方なので **通して記録だけ** 残します(変数が空だったときの事故は防げません)。同じコマンドの中で値が分かる形(`f=~/x; rm "$f"`)は止まります
- 変数の代入は完全には追いません。`FOO=1 cmd` の一時代入、同じ行の複数の代入の順、`for` の変数、`PATH=… cmd` の前置きは正しく扱えず、止めすぎたり(`for d in a b; do rm -rf "$d/"; done`)、通してしまったり(`PATH=… cmd` で外へ書く)します
- **許可の一覧もフック自身もプロジェクトの中にある**ので、Claude 自身が書き換えられます。`.claude/settings.json` の permissions に、この 2 ファイルへの Edit/Write を拒否する設定を足すことを勧めます(書式は Claude Code の文書で確かめてください)。それでも Bash のリダイレクトで書き換えられる余地は残ります
- Windows のパス形(`C:\…`・`C:/…`・`\\?\…`・`\\server\…`)は中か外か判定できないので **止めます。Windows にそのまま入れると、プロジェクトの中への書き込みも止まります**(Windows 形のパスで書き込む場合)。対応は macOS と Linux です(WSL なら Linux として動きます)。Windows のジャンクション・8.3 短縮名がプロジェクトの中から外を指す形は、対象の外です
- 完全な防御ではありません。うっかりを減らすための柵で、悪意のある相手を止める道具ではありません

## 質問・直しの依頼について
Issue は読みますが、直す約束はしません。PR も同じです。自由に fork してください。

## ライセンス
MIT。`LICENSE` を見てください。
