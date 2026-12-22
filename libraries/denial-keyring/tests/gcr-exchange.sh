#!/usr/bin/env bash
# gcr-exchange.sh TEST-BINARY: libgcr begins a secret exchange, this crate
# answers with "hunter2", and libgcr must read "hunter2" back. Needs python3
# and libgcr-base-3 (or gcr 4's libgcr-4) on the library path.
set -eu
python3 - "$1" <<'PY'
import base64, ctypes as c, os, subprocess, sys
for name in ("libgcr-4.so", "libgcr-base-3.so"):
    try:
        lib = c.CDLL(name); break
    except OSError:
        continue
lib.gcr_secret_exchange_new.restype = c.c_void_p
lib.gcr_secret_exchange_begin.restype = c.c_char_p
lib.gcr_secret_exchange_begin.argtypes = [c.c_void_p]
lib.gcr_secret_exchange_receive.argtypes = [c.c_void_p, c.c_char_p]
lib.gcr_secret_exchange_get_secret.restype = c.c_char_p
lib.gcr_secret_exchange_get_secret.argtypes = [c.c_void_p, c.POINTER(c.c_size_t)]
ex = c.c_void_p(lib.gcr_secret_exchange_new(None))
begin = lib.gcr_secret_exchange_begin(ex).decode()
out = subprocess.run([sys.argv[1], "--ignored", "--exact", "exchange::gcr::answers_gcr", "--nocapture"],
                     env={**os.environ, "GCR_BEGIN": begin}, capture_output=True, text=True).stdout
ours = base64.b64decode([l for l in out.splitlines() if l.startswith("OURS=")][0][5:])
ok = lib.gcr_secret_exchange_receive(ex, ours)
n = c.c_size_t()
secret = lib.gcr_secret_exchange_get_secret(ex, c.byref(n))
print("gcr received:", bool(ok), "secret:", secret)
sys.exit(0 if secret == b"hunter2" else 1)
PY
