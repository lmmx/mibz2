"""Complete deterministic bzip2 round trip; protocol demonstration, not a speed claim."""

import bz2
import hashlib

raw = bytes(range(256)) * 4096
compressed = bz2.compress(raw)
assert bz2.decompress(compressed) == raw
print(hashlib.sha256(raw).hexdigest())
