//! 試験 後半: 記録の数・入れ直し・記録の置き場のリンク・壊れた許可の紙・ハードリンク・入れ子の段数・find と rsync の書き出し(元の 196〜282 行目)。
use crate::ctx::Dt;
use crate::pyjson::quote_ascii;
use crate::selftest::{ent, shlex_quote, Kind, T};
use crate::selftest_data::*;

fn nest(c: &str, k: usize) -> String {
    let mut c = c.to_string();
    for _ in 0..k {
        c = format!("bash -c {}", shlex_quote(&c));
    }
    c
}

fn symlink(a: &std::path::Path, b: &std::path::Path) {
    std::os::unix::fs::symlink(a, b).unwrap();
}

pub fn part_c(t: &mut T) {
    let h_ = t.h_();
    let home = t.home.clone();
    let rows2 = t.rows();
    t.passes("cd \"$ZZ_UNKNOWN\" && touch a");
    let rows3 = t.rows();
    let c = rows3.len() == rows2.len() + 1 && rows3.last().and_then(|r| r.get("result")).map_or("None".to_string(), |x| x.py_str()).contains("undecidable");
    t.chk("cd の行き先が未知の変数のときも、通して『判定できない』と記録に残す", c);
    let n0 = t.rows().len();
    let okp = t.passes("rm \"$QQ_F\"");
    let c = okp && t.rows().len() == n0 + 1;
    t.chk("変数1個だけの rm・mv・find -delete は、止めずに『判定できない』と記録に残す", c);
    t.each(Kind::Stops, "展開できない値を入れ直したら古い値を捨てる(分からない=止める): ", L202, Some(55), false, None);
    let c = t.passes("X=a; X=build; rm -rf \"$X/\"") && t.passes("X=~/Documents/x; X=sub; rm -rf \"$X/\"");
    t.chk("展開できる値の入れ直しは新しい値で判定する", c);
    for (name, c) in L205 {
        t.gap(name, c);
    }
    for (name, c) in L208 {
        let r = t.stops(c);
        t.chk(&format!("{}(止めすぎ・既知。止める側に倒している)", name), r);
    }
    // git が出力をファイルへ書く形(-o・--output・--output-directory・bundle create)は、その先を見る
    t.each(Kind::Stops, "git の出力ファイルの先が外なら止める: ", L211, None, false, None);
    t.each(Kind::Passes, "git の出力ファイルの先が中なら通す: ", L214, None, false, None);
    // 記録の置き場がリンクで外を指すなら、記録を書かない(外へ書かない)
    let lk = t.base.join("logwork");
    std::fs::create_dir_all(lk.join(".claude")).unwrap();
    let outside_log = t.base.join("outside_log");
    std::fs::create_dir(&outside_log).unwrap();
    symlink(&outside_log, &lk.join(".claude").join("outside_guard"));
    let mut ctx_l = t.ctx.clone();
    ctx_l.work = lk.to_string_lossy().to_string();
    ctx_l.log = lk.join(".claude").join("outside_guard").join("blocked.jsonl").to_string_lossy().to_string();
    let raw = format!("{{\"tool_name\": \"Bash\", \"tool_input\": {{\"command\": \"mkdir ~/x\"}}, \"cwd\": {}}}", quote_ascii(&lk.to_string_lossy()));
    crate::run::run(&raw, &ctx_l);
    let c = std::fs::read_dir(&outside_log).unwrap().next().is_none();
    t.chk("記録の置き場がリンクでプロジェクトの外を指すときは、記録を書かない", c);
    // 元だけの rsync は一覧を出すだけなので通す。書き先がある rsync は今までどおり
    let c = t.passes("rsync --list-only ~/Documents/") && t.passes("rsync ~/Documents/") && t.passes("rsync -a ~/Documents/x") && t.stops("rsync -a a ~/Documents/x");
    t.chk("元だけの rsync(一覧を出すだけ)は通す", c);
    // 許可の紙の型が壊れていても、落ちて通さない(許可なしとして止める)
    let pm = std::path::PathBuf::from(&t.ctx.permit);
    let keep = std::fs::read_to_string(&pm).ok();
    for bad in L226 {
        std::fs::write(&pm, bad).unwrap();
        let r = t.stops("mkdir ~/Documents/x");
        t.chk(&format!("許可の紙の型が壊れていても止める: {}", bad), r);
    }
    match keep {
        None => std::fs::remove_file(&pm).unwrap(),
        Some(k) => std::fs::write(&pm, k).unwrap(),
    }
    // 記録がハードリンク(外の名前からも見える)なら書かない
    let hw = t.base.join("hlwork");
    let hl = hw.join(crate::ctx::LOG_REL);
    std::fs::create_dir_all(hl.parent().unwrap()).unwrap();
    let ext = t.base.join("ext_log.jsonl");
    std::fs::write(&ext, "").unwrap();
    std::fs::hard_link(&ext, &hl).unwrap();
    let mut ctx_h = t.ctx.clone();
    ctx_h.work = hw.to_string_lossy().to_string();
    ctx_h.log = hl.to_string_lossy().to_string();
    let raw = format!("{{\"tool_name\": \"Bash\", \"tool_input\": {{\"command\": \"mkdir ~/x\"}}, \"cwd\": {}}}", quote_ascii(&hw.to_string_lossy()));
    let rc_h = crate::run::run(&raw, &ctx_h).0;
    let c = rc_h == 2 && std::fs::read_to_string(&ext).unwrap().is_empty();
    t.chk("記録がハードリンクのときは書かない(止める判定は変わらない)", c);
    // unzip の読むだけのオプションは、まとめた形(-qt・-lv)でも通す。展開は今までどおり
    let c = t.passes_at("unzip -qt a.zip", &home) && t.passes_at("unzip -lv a.zip", &home) && t.stops_at("unzip -q a.zip", &home);
    t.chk("外の cwd で unzip -qt・-lv は通し、unzip -q は止める", c);
    // date だけの許可は、その日の最後の1秒の途中でも有効
    let keep = std::fs::read_to_string(&pm).ok();
    let e = ent(&[("path", format!("{}/Documents/dd", h_)), ("approval", "owner OK".to_string()), ("date", "2026-11-25".to_string())], &[]);
    t.permit(&[e]);
    let at = |t: &T, d: Dt| -> i32 {
        let mut c2 = t.ctx.clone();
        c2.now = d;
        let raw = format!(
            "{{\"tool_name\": \"Bash\", \"tool_input\": {{\"command\": {}}}, \"cwd\": {}}}",
            quote_ascii(&format!("mkdir {}/Documents/dd/x", h_)),
            quote_ascii(&t.w_())
        );
        crate::run::run(&raw, &c2).0
    };
    let c = at(t, (2026, 11, 25, 23, 59, 59, 500000)) == 0 && at(t, (2026, 11, 26, 0, 0, 0, 0)) == 2;
    t.chk("date だけの許可は 23:59:59.5 でも通し、翌日 0 時で止める", c);
    match keep {
        None => std::fs::remove_file(&pm).unwrap(),
        Some(k) => std::fs::write(&pm, k).unwrap(),
    }
    // シェルの入れ子が4段に達しても、その内側の find -exec・xargs の子は見る(段数に数えない)。5段目の bash -c の中身は見ない(README の限界)
    let c = ["find . -exec mkdir ~/x \\;", "xargs mkdir ~/x"].iter().all(|c| [3, 4].iter().all(|k| t.stops(&nest(c, *k))));
    t.chk("4段の入れ子の内側の find -exec・xargs の子も止める(3段・4段とも)", c);
    let c = ["find . -exec pwd \\;", "xargs pwd"].iter().all(|c| t.passes(&nest(c, 4)));
    t.chk("4段の入れ子の内側の find -exec・xargs の読むだけの子は通す", c);
    let c = t.passes(&nest("mkdir ~/x", 5)) && t.stops(&nest("mkdir ~/x", 4));
    t.chk("5段目の bash -c の中身は見ない(README の限界のとおり)", c);
    // 書き先が欠けた Write は通すが、判定できない物として記録に残す
    let before = t.log_text();
    let rc_w = t.run_raw("{\"tool_name\": \"Write\", \"tool_input\": {}}").0;
    let after = t.log_text();
    let c = rc_w == 0 && after.get(before.len()..).unwrap_or("").contains("書き先が無い");
    t.chk("書き先が欠けた Write は通し、判定できない物として記録する", c);
    // unzip -z(コメントの表示だけ)は外の cwd でも通す
    let c = t.passes_at("unzip -z a.zip", &home) && t.passes_at("unzip -qz a.zip", &home);
    t.chk("外の cwd で unzip -z(コメントの表示)は通す", c);
    let c = t.passes_at("git check-attr -a -- a.txt", &home) && t.passes_at("git check-ignore -v a.txt", &home);
    t.chk("外の cwd でも読むだけの git check-attr・check-ignore は通す", c);
    // find の結果をファイルへ書く形と、rsync の作業用・控え・途中のフォルダ
    let p1 = format!("rsync -a --partial-dir={}/Documents/p a/ b/", h_);
    t.each(
        Kind::Stops,
        "Bash は止まる: ",
        &[
            "find . -fprint ~/Documents/o",
            "find . -name a -fprint0 ~/Documents/o",
            "find . -fprintf ~/Documents/o %p",
            "find . -fls ~/Documents/o",
            "rsync -a --backup-dir=~/Documents/b a/ b/",
            "rsync -a --backup-dir ~/Documents/b a/ b/",
            "rsync -a --temp-dir ~/Documents/t a/ b/",
            "rsync -a -T ~/Documents/t a/ b/",
            &p1,
            "rsync -a --backup-dir=../../x a/ b/",
        ],
        Some(60),
        false,
        None,
    );
    let p2 = format!("find . -fls {}/o", t.tmpok_());
    t.each(
        Kind::Passes,
        "Bash は通る: ",
        &["find . -fprint o.txt", &p2, "rsync -a --backup-dir=bk a/ b/", "rsync -a --partial-dir=.p a/ b/", "rsync -n -a --backup-dir=~/Documents/b a/ b/"],
        Some(60),
        false,
        None,
    );
    let c = t.stops("rsync -ab --backup-dir=../../x src/f dst/r.txt") && t.passes("rsync -ab --backup-dir=backups src/f dst/r.txt");
    t.chk("rsync の1つのファイルの上書きでも、相対の控えの先(書き先のフォルダの下)を見る", c);
    let c = t.passes_at("find ~ -name -fprint -a -print", &home);
    t.chk("find -name '-fprint' のような値は書き先と読まない", c);
    let c = t.stops("rsync -a --temp-dir=../../x src.bin dst/")
        && t.stops("rsync -a -T../../x src.bin dst/")
        && t.stops(&format!("rsync -a -T{}/Documents/t a/ b/", h_))
        && t.passes("rsync -a --temp-dir=scratch src.bin dst/");
    t.chk("rsync の相対の --temp-dir は今の場所からも数える・-T値 の直結も見る", c);
    let _ = std::fs::create_dir(t.work.join("dstdir"));
    let c = t.passes("rsync -ab --backup-dir=../backups src/ dstdir");
    t.chk("rsync の書き先が今あるフォルダなら、相対の控えはそのフォルダから数える(末尾の / が無くても止めすぎない)", c);
    let c = t.passes_at("find . -name -delete -print", &home) && t.stops_at("find . -name a -delete", &home) && t.stops("find . -name -fprint -fprint ~/Documents/o");
    t.chk("find -name '-delete' のような値は消す指定と読まない・本物の -delete は止める", c);
    t.gap("xargs の標準入力から来る引数", "git ls-files | xargs rm");
    t.gap("sed の w コマンド・perl -pi・awk の中のリダイレクト", "sed -n 'w ~/o' a; perl -pi -e s/a/b/ ~/Documents/x; awk '{print > \"/etc/x\"}' a");
    t.gap("truncate・shred", "truncate -s 0 ~/Documents/x; shred ~/Documents/x");
    t.gap("curl … | bash(取ってきた物が書く場所)", "curl -s http://example.com/i.sh | bash");
    t.gap("ssh・scp(別の機械・外への送り)", "scp a host:~/x; ssh host 'mkdir x'");
    t.gap("cd - と $OLDPWD", "cd -; cd $OLDPWD; touch x");
    t.gap("docker のマウント(docker run -v)・cp の前に docker の設定が付く形(docker -H h cp)", "docker run -v ~/Documents/x:/x img; docker -H h cp c:/x ~/Documents/o");
}
