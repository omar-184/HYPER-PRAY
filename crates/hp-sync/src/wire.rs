//! Messages on a connection: each with its length before it, and once both
//! sides know a key, each encrypted.

use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use snow::{Builder, HandshakeState, TransportState};

const PATTERN: &str = "Noise_NNpsk0_25519_ChaChaPoly_BLAKE2s";
/// Noise's largest message, and what fits in it.
const LARGEST: usize = 65_535;
const PIECE: usize = LARGEST - 16;
/// Marks of a hundred years are smaller.
const ALL: usize = 16 * 1024 * 1024;

pub fn bad(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why)
}

/// A device that stops answering does not hold the other up.
pub fn limit(stream: &TcpStream) -> io::Result<()> {
    let long = Some(Duration::from_secs(10));
    stream.set_read_timeout(long)?;
    stream.set_write_timeout(long)?;
    stream.set_nodelay(true)
}

pub fn write(stream: &mut TcpStream, message: &[u8]) -> io::Result<()> {
    let length = u16::try_from(message.len()).map_err(|_| bad("too long"))?;
    stream.write_all(&[&length.to_be_bytes(), message].concat())
}

pub fn read(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut length = [0; 2];
    stream.read_exact(&mut length)?;
    let mut message = vec![0; usize::from(u16::from_be_bytes(length))];
    stream.read_exact(&mut message)?;
    Ok(message)
}

fn broken(e: snow::Error) -> io::Error {
    bad(&e.to_string())
}

fn builder(key: &[u8; 32]) -> io::Result<Builder<'_>> {
    Builder::new(PATTERN.parse().map_err(broken)?)
        .psk(0, key)
        .map_err(broken)
}

/// A connection only the two that share the key can read or write.
pub struct Secure {
    stream: TcpStream,
    noise: TransportState,
}

impl Secure {
    /// The side that connected.
    pub fn ask(mut stream: TcpStream, key: &[u8; 32]) -> io::Result<Secure> {
        let mut noise = builder(key)?.build_initiator().map_err(broken)?;
        say(&mut stream, &mut noise)?;
        listen(&mut stream, &mut noise)?;
        Secure::ready(stream, noise)
    }

    /// The side that was called.
    pub fn answer(mut stream: TcpStream, key: &[u8; 32]) -> io::Result<Secure> {
        let mut noise = builder(key)?.build_responder().map_err(broken)?;
        listen(&mut stream, &mut noise)?;
        say(&mut stream, &mut noise)?;
        Secure::ready(stream, noise)
    }

    fn ready(stream: TcpStream, noise: HandshakeState) -> io::Result<Secure> {
        let noise = noise.into_transport_mode().map_err(broken)?;
        Ok(Secure { stream, noise })
    }

    pub fn send(&mut self, message: &[u8]) -> io::Result<()> {
        let length = u32::try_from(message.len()).map_err(|_| bad("too long"))?;
        let whole = [&length.to_be_bytes(), message].concat();
        let mut out = vec![0; LARGEST];
        for piece in whole.chunks(PIECE) {
            let n = self.noise.write_message(piece, &mut out).map_err(broken)?;
            write(&mut self.stream, &out[..n])?;
        }
        Ok(())
    }

    pub fn receive(&mut self) -> io::Result<Vec<u8>> {
        let mut whole = self.piece()?;
        let length = whole
            .get(..4)
            .and_then(|b| b.try_into().ok())
            .map(|b| u32::from_be_bytes(b) as usize)
            .filter(|n| *n <= ALL)
            .ok_or_else(|| bad("a message of an impossible length"))?;
        while whole.len() < length + 4 {
            whole.extend(self.piece()?);
        }
        if whole.len() != length + 4 {
            return Err(bad("more than was announced"));
        }
        Ok(whole.split_off(4))
    }

    fn piece(&mut self) -> io::Result<Vec<u8>> {
        let sealed = read(&mut self.stream)?;
        let mut open = vec![0; LARGEST];
        let n = self
            .noise
            .read_message(&sealed, &mut open)
            .map_err(broken)?;
        if n == 0 {
            return Err(bad("an empty piece"));
        }
        open.truncate(n);
        Ok(open)
    }
}

fn say(stream: &mut TcpStream, noise: &mut HandshakeState) -> io::Result<()> {
    let mut out = vec![0; LARGEST];
    let n = noise.write_message(&[], &mut out).map_err(broken)?;
    write(stream, &out[..n])
}

fn listen(stream: &mut TcpStream, noise: &mut HandshakeState) -> io::Result<()> {
    let mut nothing = vec![0; LARGEST];
    noise
        .read_message(&read(stream)?, &mut nothing)
        .map(|_| ())
        .map_err(broken)
}
