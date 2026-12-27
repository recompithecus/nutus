//! gcr's secret exchange, protocol `sx-aes-1`: how the keyring prompter
//! hands a typed password back to the keyring daemon over D-Bus without the
//! password itself crossing the bus (gcr's `GcrSecretExchange`).
//!
//! Each side sends a key file headed `[sx-aes-1]` holding its `public`
//! value; the first `public` received fixes the transport key (DH over
//! RFC 3526's 1536-bit group, HKDF-SHA256, AES-128). A message that
//! carries a secret adds `secret` and `iv`, AES-128-CBC with PKCS#7
//! padding. Values are standard Base64.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use zeroize::Zeroizing;

use crate::cipher::{self, Error};
use crate::dh::{MODP_1536, Pair};

const GROUP: &str = "sx-aes-1";

/// One side of an exchange, for one prompt's whole life.
pub struct Exchange {
    pair: Pair,
    key: Option<Zeroizing<[u8; 16]>>,
}

impl Exchange {
    pub fn new() -> Result<Self, Error> {
        Ok(Self {
            pair: Pair::new(MODP_1536)?,
            key: None,
        })
    }

    /// The first message, before anything was received: our public value.
    pub fn begin(&self) -> String {
        self.message(&[])
    }

    /// Reads the other side's message: fixes the transport key from its
    /// first `public`, and returns the secret it carries, if any.
    pub fn receive(&mut self, text: &str) -> Result<Option<Zeroizing<Vec<u8>>>, Error> {
        let fields = parse(text)?;
        let field = |name: &str| {
            fields
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| STANDARD.decode(value.trim()).map_err(|_| Error::Format))
                .transpose()
        };
        if self.key.is_none() {
            let peer = field("public")?.ok_or(Error::Peer)?;
            let shared = self.pair.shared(&peer)?;
            self.key = Some(cipher::derive(&shared));
        }
        let Some(secret) = field("secret")? else {
            return Ok(None);
        };
        let secret = Zeroizing::new(secret);
        let iv = field("iv")?.ok_or(Error::Format)?;
        let key = self.key.as_ref().ok_or(Error::Peer)?;
        cipher::decrypt(key, &iv, &secret).map(Some)
    }

    /// A reply carrying `secret`, or none: our public value, and the secret
    /// encrypted under the transport key. Only after `receive`.
    pub fn send(&self, secret: Option<&[u8]>) -> Result<String, Error> {
        let Some(secret) = secret else {
            return Ok(self.message(&[]));
        };
        let key = self.key.as_ref().ok_or(Error::Peer)?;
        let (iv, data) = cipher::encrypt(key, secret)?;
        Ok(self.message(&[("secret", &data), ("iv", &iv)]))
    }

    /// Whether a `public` was received, so `send` can carry a secret.
    pub fn ready(&self) -> bool {
        self.key.is_some()
    }

    fn message(&self, more: &[(&str, &[u8])]) -> String {
        let mut text = format!("[{GROUP}]\npublic={}\n", STANDARD.encode(&self.pair.public));
        for (name, value) in more {
            text.push_str(&format!("{name}={}\n", STANDARD.encode(value)));
        }
        text
    }
}

/// The `key=value` lines of the `[sx-aes-1]` group, as GLib's key file
/// reads them: comments and blank lines skipped, other groups ignored.
fn parse(text: &str) -> Result<Vec<(String, String)>, Error> {
    let mut fields = Vec::new();
    let mut group = None;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            group = Some(name == GROUP);
            continue;
        }
        let (key, value) = line.split_once('=').ok_or(Error::Format)?;
        match group {
            Some(true) => fields.push((key.trim().to_owned(), value.trim().to_owned())),
            Some(false) => {}
            None => return Err(Error::Format),
        }
    }
    if group.is_none() {
        return Err(Error::Format);
    }
    Ok(fields)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The keyring daemon's side begins, the prompter replies with the
    /// password: the daemon reads the password, and the text on the bus
    /// does not hold it.
    #[test]
    fn a_password_crosses_encrypted() {
        let mut daemon = Exchange::new().unwrap();
        let mut prompter = Exchange::new().unwrap();
        assert_eq!(prompter.receive(&daemon.begin()).unwrap(), None);
        let reply = prompter.send(Some(b"correct horse")).unwrap();
        assert!(!reply.contains("correct horse"));
        assert!(reply.starts_with("[sx-aes-1]\npublic="));
        let password = daemon.receive(&reply).unwrap().unwrap();
        assert_eq!(&password[..], b"correct horse");
    }

    #[test]
    fn a_reply_without_a_secret_carries_only_the_public_value() {
        let daemon = Exchange::new().unwrap();
        let mut prompter = Exchange::new().unwrap();
        prompter.receive(&daemon.begin()).unwrap();
        let reply = prompter.send(None).unwrap();
        assert_eq!(reply.lines().count(), 2);
    }

    #[test]
    fn glib_key_file_spacing_and_comments_are_read() {
        let daemon = Exchange::new().unwrap();
        let begin = daemon.begin().replace("public=", "# from gcr\npublic = ");
        let mut prompter = Exchange::new().unwrap();
        prompter.receive(&format!("[other]\nx=1\n{begin}")).unwrap();
        assert!(prompter.ready());
    }

    #[test]
    fn malformed_messages_are_refused() {
        let mut prompter = Exchange::new().unwrap();
        for text in [
            "",
            "public=AAAA",
            "[sx-aes-1]\nno equals",
            "[sx-aes-1]\npublic=%%%",
        ] {
            assert!(prompter.receive(text).is_err(), "{text:?}");
        }
        assert!(
            prompter.send(Some(b"x")).is_err(),
            "no key before a public value"
        );
    }
}

/// gcr's own exchange against this one: `tests/gcr-exchange.sh` runs it with
/// libgcr's first message in `GCR_BEGIN`, and checks what gcr decrypts.
#[cfg(test)]
mod gcr {
    use super::*;

    #[test]
    #[ignore = "needs tests/gcr-exchange.sh and libgcr"]
    fn answers_gcr() {
        let begin = std::env::var("GCR_BEGIN").unwrap();
        let mut ours = Exchange::new().unwrap();
        ours.receive(&begin).unwrap();
        let sent = ours.send(Some(b"hunter2")).unwrap();
        println!("OURS={}", STANDARD.encode(sent));
    }
}
