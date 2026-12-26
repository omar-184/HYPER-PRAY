//! Brings the adhkar marks of paired devices together over the local
//! network, with no server and no account.
//!
//! One device shows a code of eight digits and the other types it. SPAKE2
//! turns the code into a strong key without giving a listener anything to
//! try codes against, and over that they agree on a random key they keep.
//! Every later meeting is a Noise session under the kept key. Calls to find
//! each other carry nothing that tells a stranger which devices they are.

mod wire;

use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use hp_core::marks::{self, Marks};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use spake2::{Ed25519Group, Identity, Password, Spake2};

use wire::{Secure, bad, read, write};

/// Where devices listen for each other's calls.
pub const PORT: u16 = 47_290;
/// How long a code can be used.
pub const CODE_LASTS: Duration = Duration::from_secs(5 * 60);
/// Wrong codes allowed before a new one is needed.
const TRIES: u32 = 3;
/// More devices than anyone has wait their turn.
const AT_ONCE: usize = 8;

const CALL: &[u8; 4] = b"HPc1";
const REPLY: &[u8; 4] = b"HPr1";
const PAIR: u8 = 0;
const SYNC: u8 = 1;

type Key = [u8; 32];
type Nonce = [u8; 16];

fn random<const N: usize>() -> io::Result<[u8; N]> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|e| io::Error::other(e.to_string()))?;
    Ok(bytes)
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Shows a paired device which key is meant, and others nothing.
fn tag(key: &Key, nonce: &Nonce) -> [u8; 16] {
    let hash = Sha256::new()
        .chain_update(b"hyper-pray call")
        .chain_update(key)
        .chain_update(nonce)
        .finalize();
    let mut tag = [0; 16];
    tag.copy_from_slice(&hash[..16]);
    tag
}

#[derive(Default, Serialize, Deserialize)]
struct Pairs {
    keys: Vec<Key>,
}

fn pairs_file(dir: &Path) -> PathBuf {
    dir.join("pairs.json")
}

fn pairs(dir: &Path) -> io::Result<Pairs> {
    match std::fs::read(pairs_file(dir)) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Pairs::default()),
        Err(e) => Err(e),
    }
}

fn keep(dir: &Path, key: Key) -> io::Result<()> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = lock(&ONE);
    let mut all = pairs(dir)?;
    all.keys.push(key);
    std::fs::create_dir_all(dir)?;
    let new = dir.join("pairs.new.json");
    std::fs::write(&new, serde_json::to_vec(&all)?)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o600))?;
    }
    std::fs::rename(new, pairs_file(dir))
}

/// Whether any device is paired with this one.
pub fn is_paired(dir: &Path) -> bool {
    pairs(dir).is_ok_and(|p| !p.keys.is_empty())
}

/// Forgets every paired device. The marks stay.
pub fn unpair(dir: &Path) -> io::Result<()> {
    match std::fs::remove_file(pairs_file(dir)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Only devices on the same network are spoken to.
fn is_near(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => ip.is_private() || ip.is_link_local() || ip.is_loopback(),
        IpAddr::V6(ip) => ip.is_loopback(),
    }
}

struct Invite {
    code: String,
    until: Instant,
    tries: u32,
}

struct Shared {
    dir: PathBuf,
    port: u16,
    invite: Mutex<Option<Invite>>,
    busy: Mutex<usize>,
    stop: AtomicBool,
}

impl Shared {
    /// The code, if it can still be used; it is spent by one use.
    fn take_try(&self) -> Option<String> {
        let mut invite = lock(&self.invite);
        let open = invite
            .as_mut()
            .filter(|i| i.tries > 0 && i.until > Instant::now())?;
        open.tries -= 1;
        Some(open.code.clone())
    }

    fn inviting(&self) -> bool {
        lock(&self.invite)
            .as_ref()
            .is_some_and(|i| i.tries > 0 && i.until > Instant::now())
    }
}

/// Answers other devices while it is kept.
pub struct Server {
    shared: Arc<Shared>,
    /// Where it hears calls.
    pub calls: SocketAddr,
}

impl Server {
    /// Starts answering, at [`PORT`] unless a test says otherwise.
    pub fn start(dir: &Path, at: SocketAddr) -> io::Result<Server> {
        let tcp = TcpListener::bind((at.ip(), 0))?;
        let udp = UdpSocket::bind(at)?;
        let calls = udp.local_addr()?;
        udp.set_read_timeout(Some(Duration::from_millis(300)))?;
        tcp.set_nonblocking(true)?;
        let shared = Arc::new(Shared {
            dir: dir.to_owned(),
            port: tcp.local_addr()?.port(),
            invite: Mutex::new(None),
            busy: Mutex::new(0),
            stop: AtomicBool::new(false),
        });
        let s = Arc::clone(&shared);
        thread::spawn(move || hear(&s, &udp));
        let s = Arc::clone(&shared);
        thread::spawn(move || welcome(&s, &tcp));
        Ok(Server { shared, calls })
    }

    /// A new code to show. The one before it stops working.
    pub fn invite(&self) -> io::Result<String> {
        // Taken from 64 bits, so that every code is as likely as any other.
        let n = u64::from_le_bytes(random()?) % 100_000_000;
        let code = format!("{n:08}");
        *lock(&self.shared.invite) = Some(Invite {
            code: code.clone(),
            until: Instant::now() + CODE_LASTS,
            tries: TRIES,
        });
        Ok(code)
    }

    /// Whether the code can still be used: no longer once a device paired.
    pub fn inviting(&self) -> bool {
        self.shared.inviting()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
    }
}

/// Answers calls that are meant for this device.
fn hear(shared: &Shared, udp: &UdpSocket) {
    let mut call = [0; 64];
    while !shared.stop.load(Ordering::Relaxed) {
        let Ok((n, from)) = udp.recv_from(&mut call) else {
            continue;
        };
        if n != 37 || &call[..4] != CALL || !is_near(from.ip()) {
            continue;
        }
        let mut nonce: Nonce = [0; 16];
        nonce.copy_from_slice(&call[5..21]);
        let known = match call[4] {
            PAIR => shared.inviting(),
            SYNC => find_key(&shared.dir, &nonce, &call[21..37]).is_some(),
            _ => false,
        };
        if known {
            let reply = [&REPLY[..], &nonce, &shared.port.to_be_bytes()].concat();
            let _ = udp.send_to(&reply, from);
        }
    }
}

fn find_key(dir: &Path, nonce: &Nonce, want: &[u8]) -> Option<Key> {
    pairs(dir)
        .ok()?
        .keys
        .into_iter()
        .find(|k| tag(k, nonce) == want)
}

fn welcome(shared: &Arc<Shared>, tcp: &TcpListener) {
    while !shared.stop.load(Ordering::Relaxed) {
        let Ok((stream, from)) = tcp.accept() else {
            thread::sleep(Duration::from_millis(50));
            continue;
        };
        if !is_near(from.ip()) || *lock(&shared.busy) >= AT_ONCE {
            continue;
        }
        *lock(&shared.busy) += 1;
        let s = Arc::clone(shared);
        thread::spawn(move || {
            // A stranger or a broken connection: nothing to tell anyone.
            let _ = stream
                .set_nonblocking(false)
                .and_then(|()| meet(&s, stream));
            *lock(&s.busy) -= 1;
        });
    }
}

fn meet(shared: &Shared, mut stream: TcpStream) -> io::Result<()> {
    wire::limit(&stream)?;
    let hello = read(&mut stream)?;
    match hello.split_first() {
        Some((&PAIR, theirs)) => {
            // Each try is counted before it is answered, so that trying
            // many at once does not help.
            let code = shared.take_try().ok_or_else(|| bad("no code is shown"))?;
            let (state, ours) = exchange(&code);
            write(&mut stream, &ours)?;
            let key = finish(state, theirs)?;
            let mut line = Secure::answer(stream, &key)?;
            let kept: Key = random()?;
            line.send(&kept)?;
            // Kept only once the other device has it.
            if line.receive()? != b"kept" {
                return Err(bad("the other device did not keep the key"));
            }
            *lock(&shared.invite) = None;
            keep(&shared.dir, kept)
        }
        Some((&SYNC, rest)) if rest.len() == 32 => {
            let mut nonce: Nonce = [0; 16];
            nonce.copy_from_slice(&rest[..16]);
            let key = find_key(&shared.dir, &nonce, &rest[16..])
                .ok_or_else(|| bad("not a paired device"))?;
            let mut line = Secure::answer(stream, &key)?;
            let theirs: Marks = serde_json::from_slice(&line.receive()?)?;
            let all = marks::update(&shared.dir, |m| m.merge(&theirs, now()))?;
            line.send(&serde_json::to_vec(&all)?)
        }
        _ => Err(bad("not a greeting")),
    }
}

fn exchange(code: &str) -> (Spake2<Ed25519Group>, Vec<u8>) {
    Spake2::<Ed25519Group>::start_symmetric(
        &Password::new(code.as_bytes()),
        &Identity::new(b"hyper-pray pairing 1"),
    )
}

fn finish(state: Spake2<Ed25519Group>, theirs: &[u8]) -> io::Result<Key> {
    let key = state.finish(theirs).map_err(|e| bad(&e.to_string()))?;
    key.try_into().map_err(|_| bad("a key of the wrong length"))
}

/// Every address a call is sent to.
fn everywhere() -> Vec<SocketAddr> {
    let mut to = vec![SocketAddr::from((Ipv4Addr::BROADCAST, PORT))];
    for interface in if_addrs::get_if_addrs().unwrap_or_default() {
        if let if_addrs::IfAddr::V4(v4) = interface.addr
            && let Some(all) = v4.broadcast
        {
            to.push(SocketAddr::from((all, PORT)));
        }
    }
    to
}

/// Calls for a device, and gives back where it can be reached.
fn find(kind: u8, nonce: &Nonce, tag: [u8; 16], to: &[SocketAddr]) -> io::Result<SocketAddr> {
    let udp = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    udp.set_broadcast(true)?;
    udp.set_read_timeout(Some(Duration::from_millis(500)))?;
    let call = [&CALL[..], &[kind], nonce, &tag].concat();
    // Wi-Fi loses such calls easily: each is sent a few times.
    for _ in 0..6 {
        for address in to {
            let _ = udp.send_to(&call, address);
        }
        let until = Instant::now() + Duration::from_millis(500);
        let mut reply = [0; 64];
        while Instant::now() < until {
            let Ok((n, from)) = udp.recv_from(&mut reply) else {
                break;
            };
            if n == 22 && &reply[..4] == REPLY && reply[4..20] == nonce[..] && is_near(from.ip()) {
                let port = u16::from_be_bytes([reply[20], reply[21]]);
                return Ok(SocketAddr::new(from.ip(), port));
            }
        }
    }
    Err(io::Error::new(
        io::ErrorKind::NotFound,
        "no device answered on this network",
    ))
}

fn connect(to: SocketAddr) -> io::Result<TcpStream> {
    let stream = TcpStream::connect_timeout(&to, Duration::from_secs(5))?;
    wire::limit(&stream)?;
    Ok(stream)
}

/// Pairs with the device showing this code, on the local network.
pub fn pair(dir: &Path, code: &str) -> io::Result<()> {
    pair_at(dir, code, &everywhere())
}

/// Pairs, calling only these addresses.
pub fn pair_at(dir: &Path, code: &str, to: &[SocketAddr]) -> io::Result<()> {
    // Typed with spaces, or in the digits ٠ to ٩, it is the same code.
    let code: String = code
        .chars()
        .filter_map(|c| match c {
            '٠'..='٩' => char::from_digit(c as u32 - '٠' as u32, 10),
            _ => c.is_ascii_digit().then_some(c),
        })
        .collect();
    let mut stream = connect(find(PAIR, &random()?, [0; 16], to)?)?;
    let (state, ours) = exchange(&code);
    write(&mut stream, &[&[PAIR], &ours[..]].concat())?;
    let key = finish(state, &read(&mut stream)?)?;
    let wrong = |_| io::Error::new(io::ErrorKind::PermissionDenied, "the code is not right");
    let mut line = Secure::ask(stream, &key).map_err(wrong)?;
    let kept: Key = line
        .receive()?
        .try_into()
        .map_err(|_| bad("a key of the wrong length"))?;
    keep(dir, kept)?;
    line.send(b"kept")
}

/// Meets every paired device that is on the network now. Gives back how
/// many were met.
pub fn sync(dir: &Path) -> io::Result<usize> {
    sync_at(dir, &everywhere())
}

/// Syncs, calling only these addresses.
pub fn sync_at(dir: &Path, to: &[SocketAddr]) -> io::Result<usize> {
    let keys = pairs(dir)?.keys;
    let mut met = 0;
    for key in &keys {
        let nonce = random()?;
        let mark = tag(key, &nonce);
        let Ok(there) = find(SYNC, &nonce, mark, to) else {
            continue;
        };
        // One that breaks off does not keep the others from being met.
        if trade(dir, key, &nonce, &mark, there).is_ok() {
            met += 1;
        }
    }
    Ok(met)
}

/// Gives a paired device this one's marks and takes in its own.
fn trade(
    dir: &Path,
    key: &Key,
    nonce: &Nonce,
    mark: &[u8; 16],
    there: SocketAddr,
) -> io::Result<()> {
    let mut stream = connect(there)?;
    write(&mut stream, &[&[SYNC], &nonce[..], mark].concat())?;
    let mut line = Secure::ask(stream, key)?;
    line.send(&serde_json::to_vec(&Marks::load(dir)?)?)?;
    let theirs: Marks = serde_json::from_slice(&line.receive()?)?;
    marks::update(dir, |m| m.merge(&theirs, now()))?;
    Ok(())
}
