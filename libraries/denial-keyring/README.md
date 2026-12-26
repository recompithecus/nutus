# denial-keyring

How Settings and the Polkit agent talk to the keyring without a secret
crossing D-Bus as plain text, and the marker that holds prompts back.

| Module | What |
|---|---|
| `session` | The Secret Service's `dh-ietf1024-sha256-aes128-cbc-pkcs7` session: Settings seals a key before `CreateItem` |
| `exchange` | gcr's secret exchange, `sx-aes-1`: the agent's keyring prompter (`org.gnome.keyring.SystemPrompter`) returns a password to the daemon with it |
| `declined` | `$XDG_RUNTIME_DIR/denial-ai/declined`: set after Cancel or three wrong passwords, cleared at the next screen unlock or by Unlock in Settings. Phonewave's `denial-ai-providers` reads and clears the same file |

Both transports are Diffie-Hellman with generator 2 over an IETF MODP
group (1024 bits for the Secret Service, 1536 for gcr), the shared secret
written at the prime's full length, HKDF-SHA256 with no salt and no info
down to 16 bytes, and AES-128-CBC with PKCS#7 padding, as gcr's `egg`
code and gnome-keyring do it.

It is a member of Settings' Cargo workspace (`apps/settings/Cargo.toml`),
and every crate it uses was already in that workspace's lock.

```sh
cd apps/settings && cargo test -p denial-keyring
```
