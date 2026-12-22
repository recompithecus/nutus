//! HKDF-SHA256 down to an AES-128 key, and AES-128-CBC with PKCS#7
//! padding: what both transports do with the shared secret.

use aes::Aes128;
use aes::cipher::{BlockModeDecrypt, BlockModeEncrypt, KeyIvInit, block_padding::Pkcs7};
use hkdf::Hkdf;
use sha2::Sha256;
use zeroize::Zeroizing;

type Encryptor = cbc::Encryptor<Aes128>;
type Decryptor = cbc::Decryptor<Aes128>;

/// What can go wrong in a transport. It never carries secret material.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// The group's prime did not parse.
    Group,
    /// The peer's public value is missing or degenerate.
    Peer,
    /// The system gave no random bytes.
    Random,
    /// Text in the exchange is malformed.
    Format,
    /// Encrypted data that does not decrypt: a wrong key or a broken
    /// message.
    Decrypt,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Error::Group => "unknown Diffie-Hellman group",
            Error::Peer => "invalid peer public value",
            Error::Random => "no random bytes",
            Error::Format => "malformed secret exchange",
            Error::Decrypt => "the secret does not decrypt",
        })
    }
}

impl std::error::Error for Error {}

pub(crate) fn random(out: &mut [u8]) -> Result<(), Error> {
    getrandom::fill(out).map_err(|_| Error::Random)
}

/// The AES key: HKDF-SHA256 of the shared secret with no salt and no info,
/// 16 bytes, as gcr's `egg_hkdf_perform` and gnome-keyring compute it.
pub(crate) fn derive(shared: &[u8]) -> Zeroizing<[u8; 16]> {
    let mut key = Zeroizing::new([0u8; 16]);
    Hkdf::<Sha256>::new(None, shared)
        .expand(&[], key.as_mut())
        .expect("16 bytes is within HKDF-SHA256's output");
    key
}

/// `plain` encrypted under `key` with a fresh IV: (IV, cipher text).
pub(crate) fn encrypt(key: &[u8; 16], plain: &[u8]) -> Result<([u8; 16], Vec<u8>), Error> {
    let mut iv = [0u8; 16];
    random(&mut iv)?;
    let mut out = vec![0u8; (plain.len() / 16 + 1) * 16];
    let length = Encryptor::new(key.into(), (&iv).into())
        .encrypt_padded_b2b::<Pkcs7>(plain, &mut out)
        .map_err(|_| Error::Decrypt)?
        .len();
    out.truncate(length);
    Ok((iv, out))
}

/// The plain text of `data`, encrypted under `key` with `iv`.
pub(crate) fn decrypt(key: &[u8; 16], iv: &[u8], data: &[u8]) -> Result<Zeroizing<Vec<u8>>, Error> {
    let iv: &[u8; 16] = iv.try_into().map_err(|_| Error::Format)?;
    if data.is_empty() || !data.len().is_multiple_of(16) {
        return Err(Error::Decrypt);
    }
    let mut out = Zeroizing::new(vec![0u8; data.len()]);
    let length = Decryptor::new(key.into(), iv.into())
        .decrypt_padded_b2b::<Pkcs7>(data, &mut out)
        .map_err(|_| Error::Decrypt)?
        .len();
    out.truncate(length);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_at_every_padding() {
        let key = [7u8; 16];
        for length in 0..40 {
            let plain: Vec<u8> = (0..length as u8).collect();
            let (iv, data) = encrypt(&key, &plain).unwrap();
            assert_eq!(data.len() % 16, 0);
            assert_eq!(*decrypt(&key, &iv, &data).unwrap(), plain);
        }
    }

    #[test]
    fn a_wrong_key_does_not_decrypt_to_the_text() {
        let (iv, data) = encrypt(&[1u8; 16], b"hunter2").unwrap();
        assert!(decrypt(&[2u8; 16], &iv, &data).map_or(true, |p| *p != b"hunter2"));
    }

    /// RFC 5869's test case 3: SHA-256, no salt, no info (first 16 bytes).
    #[test]
    fn hkdf_matches_rfc_5869() {
        let key = derive(&[0x0b; 22]);
        assert_eq!(
            *key,
            [
                0x8d, 0xa4, 0xe7, 0x75, 0xa5, 0x63, 0xc1, 0x8f, 0x71, 0x5f, 0x80, 0x2a, 0x06, 0x3c,
                0x5a, 0x31
            ]
        );
    }
}
