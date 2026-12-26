//! Diffie-Hellman over the IETF MODP groups the keyring's two transports
//! use, as gcr's `egg-dh` does it: generator 2, the shared secret written
//! big-endian at the prime's full length.

use num_bigint::BigUint;
use zeroize::Zeroizing;

use crate::cipher::{Error, random};

/// RFC 2409's group 2, 1024 bits: the Secret Service's session algorithm.
pub const MODP_1024: &str = concat!(
    "FFFFFFFFFFFFFFFFC90FDAA22168C234C4C6628B80DC1CD129024E088A67CC74",
    "020BBEA63B139B22514A08798E3404DDEF9519B3CD3A431B302B0A6DF25F1437",
    "4FE1356D6D51C245E485B576625E7EC6F44C42E9A637ED6B0BFF5CB6F406B7ED",
    "EE386BFB5A899FA5AE9F24117C4B1FE649286651ECE65381FFFFFFFFFFFFFFFF",
);

/// RFC 3526's group 5, 1536 bits: gcr's secret exchange.
pub const MODP_1536: &str = concat!(
    "FFFFFFFFFFFFFFFFC90FDAA22168C234C4C6628B80DC1CD129024E088A67CC74",
    "020BBEA63B139B22514A08798E3404DDEF9519B3CD3A431B302B0A6DF25F1437",
    "4FE1356D6D51C245E485B576625E7EC6F44C42E9A637ED6B0BFF5CB6F406B7ED",
    "EE386BFB5A899FA5AE9F24117C4B1FE649286651ECE45B3DC2007CB8A163BF05",
    "98DA48361C55D39A69163FA8FD24CF5F83655D23DCA3AD961C62F356208552BB",
    "9ED529077096966D670C354E4ABC9804F1746C08CA237327FFFFFFFFFFFFFFFF",
);

/// One side's key pair in a group.
pub struct Pair {
    prime: BigUint,
    private: BigUint,
    /// Ours, big-endian, without leading zeros.
    pub public: Vec<u8>,
}

impl Pair {
    /// A fresh pair in the group whose prime is `prime_hex`.
    pub fn new(prime_hex: &str) -> Result<Self, Error> {
        let prime = BigUint::parse_bytes(prime_hex.as_bytes(), 16).ok_or(Error::Group)?;
        let bytes = prime.to_bytes_be().len();
        let mut seed = Zeroizing::new(vec![0u8; bytes]);
        random(&mut seed)?;
        // In [2, p - 2].
        let two = BigUint::from(2u8);
        let private = BigUint::from_bytes_be(&seed) % (&prime - 3u8) + &two;
        let public = two.modpow(&private, &prime).to_bytes_be();
        Ok(Self {
            prime,
            private,
            public,
        })
    }

    /// The secret shared with the peer whose public value is `peer`,
    /// big-endian at the prime's length. A peer value outside
    /// [2, p - 2] is refused: it would make the secret guessable.
    pub fn shared(&self, peer: &[u8]) -> Result<Zeroizing<Vec<u8>>, Error> {
        let peer = BigUint::from_bytes_be(peer);
        if peer < BigUint::from(2u8) || peer > &self.prime - 2u8 {
            return Err(Error::Peer);
        }
        let secret = peer.modpow(&self.private, &self.prime).to_bytes_be();
        let length = self.prime.to_bytes_be().len();
        let mut out = Zeroizing::new(vec![0u8; length]);
        out[length - secret.len()..].copy_from_slice(&secret);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_sides_reach_one_secret() {
        for group in [MODP_1024, MODP_1536] {
            let (a, b) = (Pair::new(group).unwrap(), Pair::new(group).unwrap());
            let (ab, ba) = (a.shared(&b.public).unwrap(), b.shared(&a.public).unwrap());
            assert_eq!(*ab, *ba);
            assert_eq!(ab.len(), group.len() / 2);
        }
    }

    #[test]
    fn a_degenerate_peer_is_refused() {
        let pair = Pair::new(MODP_1024).unwrap();
        assert!(pair.shared(&[1]).is_err());
        assert!(pair.shared(&[0]).is_err());
        let prime = BigUint::parse_bytes(MODP_1024.as_bytes(), 16).unwrap();
        assert!(pair.shared(&(&prime - 1u8).to_bytes_be()).is_err());
    }
}
