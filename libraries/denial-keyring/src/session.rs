//! The client's side of the Secret Service's encrypted session,
//! `dh-ietf1024-sha256-aes128-cbc-pkcs7`: `OpenSession` trades public
//! values (RFC 2409's 1024-bit group), HKDF-SHA256 makes the AES-128 key,
//! and each secret travels as AES-128-CBC with PKCS#7 padding, its IV in
//! the secret's `parameters`.

use zeroize::Zeroizing;

use crate::cipher::{self, Error};
use crate::dh::{MODP_1024, Pair};

/// The algorithm's name for `OpenSession`.
pub const ALGORITHM: &str = "dh-ietf1024-sha256-aes128-cbc-pkcs7";

pub struct Session {
    pair: Pair,
    key: Option<Zeroizing<[u8; 16]>>,
}

/// A secret as the session carries it.
pub struct Sealed {
    /// The secret's `parameters`.
    pub iv: Vec<u8>,
    pub value: Vec<u8>,
}

impl Session {
    pub fn new() -> Result<Self, Error> {
        Ok(Self {
            pair: Pair::new(MODP_1024)?,
            key: None,
        })
    }

    /// Our public value, the input `OpenSession` takes.
    pub fn public(&self) -> &[u8] {
        &self.pair.public
    }

    /// Fixes the key from the service's public value, `OpenSession`'s
    /// output.
    pub fn open(&mut self, service: &[u8]) -> Result<(), Error> {
        let shared = self.pair.shared(service)?;
        self.key = Some(cipher::derive(&shared));
        Ok(())
    }

    pub fn seal(&self, secret: &[u8]) -> Result<Sealed, Error> {
        let key = self.key.as_ref().ok_or(Error::Peer)?;
        let (iv, value) = cipher::encrypt(key, secret)?;
        Ok(Sealed {
            iv: iv.to_vec(),
            value,
        })
    }

    pub fn unseal(&self, sealed: &Sealed) -> Result<Zeroizing<Vec<u8>>, Error> {
        let key = self.key.as_ref().ok_or(Error::Peer)?;
        cipher::decrypt(key, &sealed.iv, &sealed.value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_and_service_share_a_key() {
        let (mut client, mut service) = (Session::new().unwrap(), Session::new().unwrap());
        client.open(service.public()).unwrap();
        service.open(client.public()).unwrap();
        let sealed = client.seal(b"sk-test-4f2a").unwrap();
        assert_ne!(sealed.value, b"sk-test-4f2a");
        assert_eq!(&service.unseal(&sealed).unwrap()[..], b"sk-test-4f2a");
    }

    #[test]
    fn nothing_seals_before_the_session_opens() {
        assert!(Session::new().unwrap().seal(b"x").is_err());
    }
}
