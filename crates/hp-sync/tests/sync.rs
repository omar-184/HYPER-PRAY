//! Two devices on one network, as a phone and a laptop would be.

use std::io::ErrorKind;
use std::net::SocketAddr;
use std::path::PathBuf;

use hp_core::marks::{self, Marks};
use hp_sync::{Server, is_paired, pair_at, sync_at, unpair};
use jiff::civil::{Date, date};

const DAY: Date = date(2026, 12, 25);

struct Device(PathBuf);

impl Device {
    fn new(name: &str) -> Device {
        let dir = std::env::temp_dir().join(format!("hp-sync-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Device(dir)
    }
    fn mark(&self, prayer: usize, done: bool, at: i64) {
        marks::update(&self.0, |m| m.set(DAY, prayer, done, at)).unwrap();
    }
    fn marks(&self) -> Marks {
        Marks::load(&self.0).unwrap()
    }
    fn serve(&self) -> Server {
        Server::start(&self.0, "127.0.0.1:0".parse::<SocketAddr>().unwrap()).unwrap()
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn marks_made_apart_are_all_there_after_meeting() {
    let (phone, laptop) = (Device::new("a1"), Device::new("a2"));
    let server = laptop.serve();
    let code = server.invite().unwrap();
    // As a person types it.
    let typed: String = code
        .chars()
        .map(|c| char::from_u32('٠' as u32 + c.to_digit(10).unwrap()).unwrap())
        .collect();
    pair_at(
        &phone.0,
        &format!("{} {}", &typed[..8], &typed[8..]),
        &[server.calls],
    )
    .unwrap();
    assert!(is_paired(&phone.0));

    phone.mark(0, true, 1_000);
    phone.mark(1, true, 2_000);
    laptop.mark(3, true, 3_000);
    // Marked on both, then taken back on the phone.
    laptop.mark(4, true, 4_000);
    phone.mark(4, false, 5_000);
    assert_eq!(sync_at(&phone.0, &[server.calls]).unwrap(), 1);
    assert_eq!(phone.marks(), laptop.marks());
    let said = [0, 1, 2, 3, 4].map(|p| laptop.marks().done(DAY, p));
    assert_eq!(said, [true, true, false, true, false]);
}

#[test]
fn years_of_marks_fit() {
    let (phone, laptop) = (Device::new("b1"), Device::new("b2"));
    let server = laptop.serve();
    pair_at(&phone.0, &server.invite().unwrap(), &[server.calls]).unwrap();
    marks::update(&phone.0, |m| {
        for n in 0..5_000 {
            let day = DAY.saturating_sub(jiff::ToSpan::days(n));
            (0..5).for_each(|p| m.set(day, p, true, 1_000 + n));
        }
    })
    .unwrap();
    sync_at(&phone.0, &[server.calls]).unwrap();
    assert_eq!(phone.marks(), laptop.marks());
}

#[test]
fn a_wrong_code_does_not_pair_and_tries_run_out() {
    let (phone, laptop) = (Device::new("c1"), Device::new("c2"));
    let server = laptop.serve();
    let code = server.invite().unwrap();
    let wrong = if code == "00000000" {
        "11111111"
    } else {
        "00000000"
    };
    for _ in 0..3 {
        let e = pair_at(&phone.0, wrong, &[server.calls]).unwrap_err();
        assert_eq!(e.kind(), ErrorKind::PermissionDenied, "{e}");
    }
    // Now not even the right one.
    assert!(pair_at(&phone.0, &code, &[server.calls]).is_err());
    assert!(!is_paired(&phone.0) && !is_paired(&laptop.0));
}

#[test]
fn a_code_works_once() {
    let (phone, thief, laptop) = (Device::new("d1"), Device::new("d2"), Device::new("d3"));
    let server = laptop.serve();
    let code = server.invite().unwrap();
    pair_at(&phone.0, &code, &[server.calls]).unwrap();
    assert!(pair_at(&thief.0, &code, &[server.calls]).is_err());
}

#[test]
fn strangers_are_not_answered() {
    let (phone, laptop, other) = (Device::new("e1"), Device::new("e2"), Device::new("e3"));
    let (server, elsewhere) = (laptop.serve(), other.serve());
    pair_at(&phone.0, &server.invite().unwrap(), &[server.calls]).unwrap();
    laptop.mark(0, true, 1);
    assert_eq!(sync_at(&phone.0, &[elsewhere.calls]).unwrap(), 0);
    unpair(&laptop.0).unwrap();
    assert_eq!(sync_at(&phone.0, &[server.calls]).unwrap(), 0);
    assert_eq!(phone.marks(), Marks::default());
}
