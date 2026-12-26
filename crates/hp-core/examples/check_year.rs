//! Compares every time with a reference file made by the adhkar app's engine:
//! `check_year times.csv [hijri.csv]`.
use hp_core::{cities, hijri, times};

fn main() {
    let files: Vec<String> = std::env::args().skip(1).collect();
    let (mut n, mut bad) = (0, 0);
    for line in std::fs::read_to_string(&files[0]).unwrap().lines() {
        let f: Vec<&str> = line.split(',').collect();
        let day: jiff::civil::Date = f[1].parse().unwrap();
        let zero = day
            .to_zoned(jiff::tz::TimeZone::UTC)
            .unwrap()
            .timestamp()
            .as_millisecond();
        let got = times::of_day(cities::find(f[0]), day, &[0; 5]);
        for (i, want) in [0, 2, 3, 4, 5].into_iter().zip(&f[2..]) {
            n += 1;
            if (got[i] - zero) / 60_000 != want.parse::<i64>().unwrap() {
                bad += 1;
                if bad < 10 {
                    println!("{line}: {i} {}", (got[i] - zero) / 60_000);
                }
            }
        }
    }
    println!("{n} times, {bad} differ");
    let (mut n, mut off) = (0, 0);
    if let Some(file) = files.get(1) {
        for line in std::fs::read_to_string(file).unwrap().lines() {
            let f: Vec<&str> = line.split(',').collect();
            let h = hijri::of(f[0].parse().unwrap(), 0);
            n += 1;
            if format!("{},{},{}", h.year, h.month, h.day) != f[1..].join(",") {
                off += 1;
                if off < 5 {
                    println!("{line}: {h:?}");
                }
            }
        }
        println!("{n} Hijri dates, {off} differ");
    }
    std::process::exit(i32::from(bad + off > 0));
}
