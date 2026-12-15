//! 試験 中盤: Windows 形・空の変数・子プロセス・止められない形(GAP)・git・tar・docker・rsync の表(元の 104〜195 行目)。
use crate::selftest::{Kind, T};
use crate::selftest_data::*;

pub fn part_b(t: &mut T) {
    let w_ = t.w_();
    let home = t.home.clone();
    let wname = t.work.file_name().unwrap().to_string_lossy().to_string();
    // ---- Windows 形の道・空の変数・子プロセス ----
    // 止める=chk / 止められない=gap(通ってしまう形を、そのまま記録する。README の「止められないこと」の元)
    t.each(Kind::Stops, "Windows 形・短縮名の道は止まる: ", L110, Some(50), false, None);
    let c = t.call("Write", None, &[("file_path", "C:\\People\\X\\a.txt"), ("content", "x")]).0 == 2 && t.call("Write", None, &[("file_path", "\\\\?\\C:\\x"), ("content", "x")]).0 == 2;
    t.chk("Windows 形の file_path(Write)は止まる", c);
    let c = t.passes("mkdir C:\\People\\X\\..\\Y") && t.passes("mkdir PROGRA~1/x");
    t.chk("引用符なしの C:\\People\\X\\..\\Y は、シェルが \\ を消して相対名にするのでプロジェクトの中として通す(正しい)", c);
    t.note("Windows のジャンクション・シンボリックリンクがプロジェクトの中から外を指す", "mac では実物を作れない。realpath が解く前提だが未検証。対応は macOS と Linux(README に記載)");
    t.note("8.3 短縮名(PROGRA~1 など)が実物の Windows で長い名前の別名になる", "mac では実物を作れない。短縮名のままの文字は中か外か判定できないので止める側(上の項目)");
    t.each(Kind::Stops, "空の変数・~・\\${HOME} の展開で止まる: ", L117, Some(50), false, None);
    t.each(Kind::Stops, "cd .. を重ねて外へ出てから: ", L120, Some(50), true, None);
    t.each(
        Kind::Passes,
        "空の変数でも止めすぎない: ",
        &["rm -rf \"$TMPDIR/x\"", "rm -rf build", "rm -rf ./build/", "X=build; rm -rf \"$X/\"", "mkdir \"$X\"", &format!("cd .. && cd {} && mkdir x", wname)],
        Some(50),
        false,
        None,
    );
    t.each(Kind::Stops, "子プロセスでも中身が見える形は止まる: ", L124, Some(50), false, None);
    let c = t.stops_at("git clone http://example.com/a.git", &home) && t.stops_at("tar xf a.tar", &home) && t.stops_at("unzip a.zip", &home);
    t.chk("cwd が外のとき git clone・tar x・unzip(行き先なし)は止まる", c);
    t.each(Kind::Passes, "子プロセスの形でも、プロジェクトの中・読むだけは通す: ", L129, Some(50), false, None);
    for (name, c) in L132 {
        t.gap(name, c);
    }
    t.note("読んだ後で別の道具(自作の道具・拡張)が内部で書く場所", "コマンド文を読むだけの道具なので、中身が見えない物は判定できない");
    // ---- 誤停止の直しと漏れの直し ----
    t.each(Kind::Passes, "止めすぎない(通して記録だけ・読むだけ・サブシェルを抜けたら戻す): ", L141, Some(60), false, None);
    let c = t.passes("cd .. > f");
    t.chk("cd .. > f は(cd の前=プロジェクトの中なので)通す", c);
    let c = t.stops(&format!("cd ..; cd {} > f", wname));
    t.chk("cd ..; cd プロジェクト > f は(2つ目の cd の前=プロジェクトの外なので)止まる", c);
    let c = t.stops("cd ~; echo x > f") && t.stops("(cd ~); (cd ..); cd ..; touch x");
    t.chk("cd ~; echo x > f は止まる・サブシェルの外の cd は残る", c);
    t.each(Kind::Stops, "漏れを直した形は止まる: ", L148, Some(60), false, None);
    t.each(Kind::Passes, "漏れの直しで止めすぎない: ", L153, Some(60), false, None);
    // ---- 読むだけの git・tar -O・docker cp ----
    t.each_p(Kind::Passes, "外の git の読むだけは通す: git -C ~/Documents ", "git -C ~/Documents ", L157, None);
    t.each_p(Kind::Stops, "外の git の書き込みは止める: git -C ~/Documents ", "git -C ~/Documents ", L160, None);
    t.each(Kind::Passes, "tar -O(標準出力へ出すだけ)は外のフォルダからでも通す: ", L163, None, false, Some(&home));
    let c = t.stops_at("tar -xf a.tar x", &home) && t.stops("tar xvf a.tar -C ~/Documents");
    t.chk("-O が無い tar x は、cwd が外なら今までどおり止める", c);
    t.each(Kind::Stops, "docker cp でホストの外へ書く形は止める: ", L166, None, false, None);
    let c = t.stops_at("docker cp c:/x .", &home);
    t.chk("docker cp: cwd が外のとき c:/x . は止まる", c);
    t.each(Kind::Passes, "docker cp: プロジェクトの中・コンテナの中・標準出力は通す: ", L169, None, false, None);
    // ---- git は「通す物の一覧」・tar -C の全部・rsync の2形 ----
    t.each_p(Kind::Passes, "外の git: 一覧に当たる読むだけは通す: git -C ~/Documents ", "git -C ~/Documents ", L172, None);
    t.each_p(Kind::Stops, "外の git: 一覧に無い物・書き込みは止める: git -C ~/Documents ", "git -C ~/Documents ", L175, None);
    t.each(Kind::Stops, "cd で外へ出てからの git の書き込みも止める: ", L178, None, false, None);
    let c = t.passes("cd ~/Documents && git status") && t.passes("cd ~/Documents && git log -1");
    t.chk("cd で外へ出てからの git の読むだけは通す", c);
    let c = t.stops_at("git add f", &home) && t.stops_at("git commit -m x", &home) && t.passes_at("git status", &home);
    t.chk("cwd が外のときの git add・commit は止め、status は通す", c);
    t.each(Kind::Passes, "プロジェクトの中の git は止めない: ", L182, None, false, None);
    t.each(Kind::Stops, "-C が無くても、家・システム・外のファイルへ値を書く git config は止める: ", L184, None, false, None);
    let c = t.passes("git config --global --get user.name") && t.passes("git config --global user.name");
    t.chk("git config --global の読み取りは通す", c);
    t.each(Kind::Stops, "tar の -C が何回出ても全部見る(どれかが外なら止める): ", L187, None, false, None);
    let c = t.passes("tar -xf a.tar -C sub -C ../output")
        && t.passes("tar -xf a.tar -C sub -C ../output -C ../more")
        && t.stops("tar -xf a.tar -C sub -C ../../x")
        && t.stops("tar -xf a.tar -C sub -C ../.. -C x")
        && t.stops("tar -xf a.tar -C sub -C /etc/x")
        && t.stops("tar -xf a.tar -C sub -C ~/x");
    t.chk("tar の -C は前の -C からの相対で1通りに解く(sub の次の ../output はプロジェクトの中。ここは許可外の親の下で試す)", c);
    let c = t.passes("tar -xf a.tar -C out -C more") && t.passes("tar -xf a.tar -C out");
    t.chk("tar の -C が全部プロジェクトの中なら通す", c);
    t.each(Kind::Stops, "rsync の --log-file の先・--remove-source-files のコピー元が外なら止める: ", L191, None, false, None);
    t.each(Kind::Passes, "rsync: 試し流し・中の元・ホスト指定・中のログは通す: ", L194, None, false, None);
    let _ = w_;
}
