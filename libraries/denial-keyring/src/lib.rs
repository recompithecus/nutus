//! The keyring's transport, shared by Settings and the Polkit agent.
//!
//! - `session`: the Secret Service's `dh-ietf1024-sha256-aes128-cbc-pkcs7`
//!   algorithm, so a key Settings saves never crosses D-Bus as plain text.
//! - `exchange`: gcr's secret exchange (`sx-aes-1`), so a password the
//!   keyring prompter returns never crosses D-Bus as plain text.
//! - `declined`: the marker that holds prompts back after Cancel or three
//!   wrong passwords, until the next screen unlock or Unlock in Settings.
//!
//! Both transports are Diffie-Hellman over an IETF MODP group, HKDF-SHA256
//! down to an AES-128 key, and AES-128-CBC with PKCS#7 padding (`dh`,
//! `cipher`).

mod cipher;
pub mod declined;
mod dh;
pub mod exchange;
pub mod session;

pub use cipher::Error;
