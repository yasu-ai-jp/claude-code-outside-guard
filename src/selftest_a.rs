//! 試験 前半: Write 系・Bash の止める形と通す形・許可の一覧・壊れた入力と記録(元の 23〜103 行目)。
use crate::pyjson::loads;
use crate::selftest::{ent, Kind, T};
use crate::selftest_data::*;

pub fn part_a(t: &mut T) {
    let h_ = t.h_();
    let w_ = t.w_();
    let tmpok_ = t.tmpok_();
    let home = t.home.clone();
    // ---- Write 系 ----
    for (p, label) in [
        (format!("{}/a.txt", w_), "プロジェクトの中"),
        (format!("{}/.claude/projects/x/notes/m.md", h_), "~/.claude"),
        (format!("{}/t", tmpok_), "一時のプロジェクト"),
        ("/dev/null".to_string(), "/dev/null"),
        (format!("{}/work-link/new.txt", h_), "~/work-link(リンク越しのプロジェクト)"),
    ] {
        let r = t.call("Write", None, &[("file_path", &p), ("content", "x")]).0 == 0;
        t.chk(&format!("Write は通る: {}", label), r);
    }
    for (p, label) in [
        (format!("{}/x.txt", h_), "ホーム直下"),
        (format!("{}/Documents/x.txt", h_), "Documents"),
        (format!("{}/Desktop/x.txt", h_), "Desktop"),
        (format!("{}/link/x.txt", w_), "リンク越しに外へ出る道"),
        (format!("{}/../x.txt", w_), "../ でプロジェクトの外へ"),
        ("~/x.txt".to_string(), "~ 始まり"),
    ] {
        let (rc, err) = t.call("Write", None, &[("file_path", &p), ("content", "x")]);
        t.chk(&format!("Write は止まる: {}", label), rc == 2 && err.contains("outside_guard_permit.json"));
    }
    for (tool, key) in L28 {
        let r = t.call(tool, None, &[(key, &format!("{}/Documents/a", h_))]).0 == 2 && t.call(tool, None, &[(key, &format!("{}/a", w_))]).0 == 0;
        t.chk(&format!("{} も外は止まり、中は通る", tool), r);
    }
    let r = t.call("Write", None, &[("file_path", "a.txt")]).0 == 0 && t.call("Write", Some(&home), &[("file_path", "a.txt")]).0 == 2;
    t.chk("相対の file_path は cwd から解く(プロジェクトの中=通る・外=止まる)", r);
    // ---- Bash: 止める操作 ----
    t.each(Kind::Stops, "Bash は止まる: ", L33, Some(60), false, None);
    // 先のフォルダの別の書き方(--target-directory=・略した名前・値の直結・まとめた短いオプション)
    t.each(Kind::Stops, "Bash は止まる(先のフォルダの書き方): ", L38, Some(60), false, None);
    t.each(Kind::Passes, "Bash は通る(先のフォルダが中): ", L54, Some(60), false, None);
    // 「-」という名のファイルを書き先にする形(cp・mv・ln・install の - は標準出力ではない)
    t.each(Kind::Stops, "Bash は止まる(- という名の書き先): ", L60, Some(60), false, None);
    t.each(Kind::Passes, "Bash は通る(中の - と install): ", L62, Some(60), false, None);
    let c = t.stops("cd ~ && mkdir x");
    t.chk("cd ~ && mkdir x は止まる", c);
    let c = t.stops("cd ~/Documents; touch a");
    t.chk("cd ~/Documents; touch a は止まる", c);
    let c = t.stops("cd ~ && echo x > f");
    t.chk("cd で外へ出てから相対パスのリダイレクト", c);
    let c = t.stops("(cd ~ && touch a)");
    t.chk("サブシェル (cd ~ && touch a) も止まる", c);
    let c = t.stops("D=~/x; mkdir $D");
    t.chk("変数に入れた外の道 D=~/x; mkdir $D は止まる", c);
    let c = t.stops("export D=$HOME/x && mkdir $D");
    t.chk("export つきの変数も止まる", c);
    let c = t.stops("cat > ~/f <<EOF\nbody\nEOF");
    t.chk("heredoc で外へ書く cat > ~/f <<EOF は止まる", c);
    let c = t.stops("touch link/a");
    t.chk("プロジェクトの中からリンク越しに外へ作る(touch link/a)は止まる", c);
    let c = t.stops("ls && echo ok && mkdir ~/Documents/x");
    t.chk("&& でつないだ後ろの外への操作も止まる", c);
    let c = t.stops("echo `mkdir ~/Documents/x`");
    t.chk("バッククォートの中の外への操作も止まる", c);
    // ---- Bash: 通す操作 ----
    t.each(Kind::Passes, "Bash は通る: ", L75, Some(60), true, None);
    let c = t.passes(&format!("cd ~ && cd {} && mkdir x", w_));
    t.chk("cd ~ してプロジェクトへ戻れば相対の操作は通る", c);
    let c = t.stops_at("mkdir x", &home);
    t.chk("cwd がプロジェクトの外のとき、相対パスの mkdir は止まる", c);
    // ---- 許可の紙 ----
    let ok_e: Vec<(&str, String)> = vec![("path", format!("{}/Documents/ok", h_)), ("approval", "owner OK".to_string()), ("date", "2026-11-25".to_string())];
    t.permit(&[ent(&ok_e, &[])]);
    let c = t.call("Write", None, &[("file_path", &format!("{}/Documents/ok/a", h_))]).0 == 0 && t.passes("mkdir ~/Documents/ok/sub") && t.passes("echo x > ~/Documents/ok/f");
    t.chk("許可の紙にある道(期限内)は通る(Write・Bash とも)", c);
    let c = t.stops("mkdir ~/Documents/other") && t.call("Write", None, &[("file_path", &format!("{}/Documents/okx/a", h_))]).0 == 2;
    t.chk("許可の紙にない道は止まる", c);
    t.permit(&[ent(&ok_e, &[("expires", "2026-11-25T11:59:59")])]);
    let (rc, err) = t.call("Write", None, &[("file_path", &format!("{}/Documents/ok/a", h_))]);
    t.chk("期限切れは通さず、期限切れと知らせる", rc == 2 && err.contains("expired"));
    t.permit(&[ent(&ok_e, &[("approval", "  ")])]);
    let c = t.call("Write", None, &[("file_path", &format!("{}/Documents/ok/a", h_))]).0 == 2;
    t.chk("承認の原文が空なら無効", c);
    let base_s = t.base.to_string_lossy().to_string();
    t.permit(&[ent(&ok_e, &[("path", &h_)]), ent(&ok_e, &[("path", "/")]), ent(&ok_e, &[("path", &base_s)])]);
    let c = t.call("Write", None, &[("file_path", &format!("{}/Documents/a", h_))]).0 == 2 && t.call("Write", None, &[("file_path", "/etc/x")]).0 == 2;
    t.chk("広すぎる道(ホーム・/・ホームの上)は無効", c);
    t.permit(&[ent(&ok_e, &[("expires", "2026-11-26T00:00:00"), ("date", "2026-11-24")])]);
    let c = t.call("Write", None, &[("file_path", &format!("{}/Documents/ok/a", h_))]).0 == 0;
    t.chk("期限が先なら日付が前でも通る(期限が優先)", c);
    std::fs::write(&t.ctx.permit, "壊れ").unwrap();
    let c = t.call("Write", None, &[("file_path", &format!("{}/Documents/ok/a", h_))]).0 == 2;
    t.chk("許可の紙が壊れていれば通さない(止める側に倒す)", c);
    std::fs::remove_file(&t.ctx.permit).unwrap();
    std::env::set_var("GUARD_OK", "1");
    std::env::set_var("PROJECT_OK", "1");
    let c = t.stops("mkdir ~/x") && t.call("Write", None, &[("file_path", &format!("{}/x", h_))]).0 == 2;
    t.chk("環境変数では外せない(抜け道が無い)", c);
    // ---- 壊れた入力・記録 ----
    for raw in L98 {
        let (rc, err) = t.run_raw(raw);
        t.chk(&format!("壊れた入力は止めずに通す: {}", crate::pystr::repr_str(&crate::pystr::head_chars(raw, 30))), rc == 0 && err.is_empty());
    }
    let rows = t.rows();
    let c = rows.iter().any(|r| r.get("result").map(|x| x.py_str()) == Some("blocked".into()) && r.get("op").map(|x| x.py_str()) == Some("mkdir".into()) && r.get("path").is_some_and(|x| x.truthy()));
    t.chk("止めた件が .claude/outside_guard/blocked.jsonl に残る(道・操作・コマンド)", c);
    let c = rows.iter().any(|r| r.get("result").map_or("None".to_string(), |x| x.py_str()).contains("crashed"));
    t.chk("落ちた・読めない入力も記録に『落ちた(通した)』と残る", c);
    let c = t.passes("mkdir $UNKNOWN_X/x") && t.rows().iter().any(|r| r.get("result").map_or("None".to_string(), |x| x.py_str()).contains("undecidable"));
    t.chk("判定できない変数(例 mkdir $UNKNOWN/x)は通して『判定できない』と記録", c);
    let _ = loads; // (記録の行の読みは t.rows())
}
