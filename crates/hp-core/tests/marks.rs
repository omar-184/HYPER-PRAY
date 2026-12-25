//! Marks from two devices always end the same, and none is lost.

use hp_core::marks::{Marks, update};
use jiff::civil::{Date, date};

const DAY: Date = date(2026, 12, 25);

#[test]
fn any_order_of_meeting_ends_the_same() {
    // Three devices, every small history of changes, both orders.
    for seed in 0..500_u64 {
        let mut x = seed * 7919 + 1;
        let mut next = |n: u64| {
            x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (x >> 33) % n
        };
        let mut d = [Marks::default(), Marks::default(), Marks::default()];
        for _ in 0..12 {
            let (who, prayer) = (next(3) as usize, next(5) as usize);
            d[who].set(DAY, prayer, next(2) == 1, next(4) as i64);
        }
        let [a, b, c] = d;
        let join = |order: [&Marks; 3]| {
            let mut all = Marks::default();
            order.iter().for_each(|m| all.merge(m, 10));
            all
        };
        let all = join([&a, &b, &c]);
        assert_eq!(all, join([&c, &b, &a]));
        assert_eq!(all, join([&b, &a, &c]));
        let mut again = all.clone();
        again.merge(&a, 10);
        assert_eq!(all, again);
    }
}

#[test]
fn a_change_counts_even_when_the_clock_went_back() {
    let mut m = Marks::default();
    m.set(DAY, 0, true, 1_000);
    m.set(DAY, 0, false, 10);
    assert!(!m.done(DAY, 0));
    let mut other = Marks::default();
    other.set(DAY, 0, true, 1_000);
    other.merge(&m, 1_000);
    assert!(!other.done(DAY, 0));
}

#[test]
fn nonsense_from_another_device_is_left_out() {
    let theirs: Marks = serde_json::from_str(
        r#"{"2026-12-25/0":{"at":9000000000000,"done":true},
            "../../etc/0":{"at":1,"done":true},
            "2026-12-25/7":{"at":1,"done":true}}"#,
    )
    .unwrap();
    let mut m = Marks::default();
    m.merge(&theirs, 1_000);
    assert_eq!(m, Marks::default());
}

#[test]
fn a_damaged_file_is_never_written_over() {
    let dir = std::env::temp_dir().join(format!("hp-marks-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("marks.json"), "{\"2026").unwrap();
    assert!(update(&dir, |m| m.set(DAY, 0, true, 1)).is_err());
    assert_eq!(std::fs::read(dir.join("marks.json")).unwrap(), b"{\"2026");
    std::fs::remove_dir_all(dir).unwrap();
}
