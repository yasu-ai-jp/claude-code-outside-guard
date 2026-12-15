//! cargo test: `--selftest` と同じ全項目(表は src/selftest*.rs に1か所だけ置いて共有)。
#[cfg(unix)]
#[test]
fn selftest_all_items() {
    let r = outside_guard::selftest::run_all(true).expect("self-test setup");
    assert!(r.failed.is_empty(), "NG items: {:#?}", r.failed);
    assert_eq!(r.items, outside_guard::selftest::EXPECTED_ITEMS, "item count");
}
