#!/usr/bin/env python3
"""Copy an SPI1 file, replacing only its oracle CHECK value final_n (header u64 #7, byte offset 4 + 6*8) with a
given value, so the E1 harness's oracle assert (ck main.rs:1284, consumer's own wired length == oracle final_n)
does not stop the run before the consumer's own guards (chase single-cycle) are reached.
usage: python3 -I patch_final_n.py IN OUT NEW_FINAL_N"""
import struct, sys
b = bytearray(open(sys.argv[1], "rb").read())
assert b[:4] == b"SPI1"
old = struct.unpack_from("<Q", b, 4 + 6 * 8)[0]
struct.pack_into("<Q", b, 4 + 6 * 8, int(sys.argv[3]))
open(sys.argv[2], "wb").write(b)
print(f"final_n {old} -> {sys.argv[3]}")
