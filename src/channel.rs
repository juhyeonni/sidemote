use std::net::{Shutdown, TcpStream};

use snow::{Builder, TransportState};
use tungstenite::{Message, WebSocket};

const PROTOCOL: &str = "Noise_NNpsk0_25519_ChaChaPoly_SHA256";
const HELLO: &[u8] = br#"{"t":"hello"}"#;
const TAG: usize = 16;

/// An encrypted connection to a phone that knows the code. The code itself is never sent, and
/// every connection has fresh keys, so a code that leaks later does not open recorded traffic.
pub struct Channel {
    socket: WebSocket<TcpStream>,
    noise: TransportState,
}

impl Channel {
    pub fn open(mut socket: WebSocket<TcpStream>, code: &str) -> Option<Self> {
        let key: &[u8; 32] = code.as_bytes().try_into().ok()?;
        let mut handshake = Builder::new(PROTOCOL.parse().ok()?)
            .psk(0, key)
            .ok()?
            .build_responder()
            .ok()?;
        let mut buffer = [0; 128];
        handshake
            .read_message(&read_binary(&mut socket)?, &mut buffer)
            .ok()?;
        let length = handshake.write_message(&[], &mut buffer).ok()?;
        socket
            .send(Message::binary(buffer[..length].to_vec()))
            .ok()?;
        let noise = handshake.into_transport_mode().ok()?;
        let mut channel = Self { socket, noise };
        // The first message could have been a recording. Only the real phone can write a second.
        (channel.read()?.trim_ascii_end() == HELLO).then_some(channel)
    }

    pub fn read(&mut self) -> Option<Vec<u8>> {
        let sealed = read_binary(&mut self.socket)?;
        let mut plain = vec![0; sealed.len()];
        let length = self.noise.read_message(&sealed, &mut plain).ok()?;
        plain.truncate(length);
        Some(plain)
    }

    pub fn send(&mut self, text: &str) -> Option<()> {
        let mut sealed = vec![0; text.len() + TAG];
        self.noise
            .write_message(text.as_bytes(), &mut sealed)
            .ok()?;
        self.socket.send(Message::binary(sealed)).ok()
    }

    pub fn stream(&self) -> &TcpStream {
        self.socket.get_ref()
    }
}

impl Drop for Channel {
    fn drop(&mut self) {
        let _ = self.stream().shutdown(Shutdown::Write);
    }
}

fn read_binary(socket: &mut WebSocket<TcpStream>) -> Option<Vec<u8>> {
    loop {
        match socket.read().ok()? {
            Message::Binary(data) => return Some(data.into()),
            Message::Ping(_) | Message::Pong(_) => {}
            _ => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;
    use std::thread;

    use snow::HandshakeState;
    use tungstenite::protocol::Role;

    use super::*;

    const CODE: &str = "0123456789abcdef0123456789abcdef";

    fn phone(code: &str) -> HandshakeState {
        let key: &[u8; 32] = code.as_bytes().try_into().unwrap();
        let builder = Builder::new(PROTOCOL.parse().unwrap());
        builder.psk(0, key).unwrap().build_initiator().unwrap()
    }

    /// Runs the phone's side against a Mac that knows CODE. True if the Mac let it in.
    fn accepted(phone_side: impl FnOnce(&mut WebSocket<TcpStream>)) -> bool {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let mac = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            Channel::open(WebSocket::from_raw_socket(stream, Role::Server, None), CODE).is_some()
        });
        let stream = TcpStream::connect(address).unwrap();
        phone_side(&mut WebSocket::from_raw_socket(stream, Role::Client, None));
        mac.join().unwrap()
    }

    fn greet(socket: &mut WebSocket<TcpStream>, noise: &mut HandshakeState) -> Vec<u8> {
        let mut buffer = [0; 128];
        let length = noise.write_message(&[], &mut buffer).unwrap();
        let hello = buffer[..length].to_vec();
        let _ = socket.send(Message::binary(hello.clone()));
        hello
    }

    #[test]
    fn lets_in_a_phone_with_the_code() {
        assert!(accepted(|socket| {
            let mut noise = phone(CODE);
            greet(socket, &mut noise);
            let answer = read_binary(socket).unwrap();
            noise.read_message(&answer, &mut [0; 128]).unwrap();
            let mut noise = noise.into_transport_mode().unwrap();
            let mut sealed = [0; 128];
            let length = noise.write_message(HELLO, &mut sealed).unwrap();
            let _ = socket.send(Message::binary(sealed[..length].to_vec()));
        }));
    }

    #[test]
    fn refuses_another_code() {
        assert!(!accepted(|socket| {
            greet(socket, &mut phone("ffffffffffffffffffffffffffffffff"));
            assert!(read_binary(socket).is_none());
        }));
    }

    #[test]
    fn refuses_a_recorded_greeting() {
        let mut recorded = Vec::new();
        accepted(|socket| recorded = greet(socket, &mut phone(CODE)));
        assert!(!accepted(|socket| {
            let _ = socket.send(Message::binary(recorded.clone()));
            // The Mac answers, but the recording cannot go on from there.
            assert!(read_binary(socket).is_some());
            let _ = socket.send(Message::binary(recorded));
        }));
    }
}
