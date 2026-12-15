"""Compare full Vec or diagnostic with stock, including fresh multi-block CRC cases."""

import bz2
import hashlib
import random
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

from fixtures import suite

here = Path(__file__).resolve().parent
target = here.parents[2] / "target/borrowed-mask-tour"


def binary(x):
    return "".join(f"{c:08b}" for c in x)


def stitch(parts):
    # Independently reframe trusted tiny blocks. The bit offsets range
    # over every alignment. No such information goes to a decoder.
    eos = f"{0x177245385090:048b}"
    body = binary(b"BZh9")
    combined = 0
    starts = []
    for part in parts:
        bits = binary(bz2.compress(part))
        start = bits.rindex(eos)
        crc = int(bits[80:112], 2)
        combined = ((combined << 1 | combined >> 31) & 0xFFFFFFFF) ^ crc
        starts.append(len(body))
        body += bits[32:start]
    body += eos + f"{combined:032b}"
    body += "0" * (-len(body) % 8)
    stream = int(body, 2).to_bytes(len(body) // 8, "big")
    assert bz2.decompress(stream) == b"".join(parts)
    return stream, starts


def flipped(x, i):
    buf = bytearray(x)
    buf[i // 8] ^= 1 << (7 - i % 8)
    return bytes(buf)


valid, broken = suite(target / "train.bz2")
r = random.Random(932)
offsets = set()
for i in range(20):
    msg, starts = stitch(
        [
            r.randbytes(2560 + 31 * i),
            r.randbytes(49 + i),
            b"Z" * 63,
            r.randbytes(137 + i),
        ]
    )
    valid.extend([msg, msg + msg])
    offsets.update(s % 8 for s in starts[1:])
    for at in [
        starts[1],
        starts[1] + 48,
        starts[2] + 48,
        starts[3] + 48,
        len(msg) * 8 - 9,
    ]:
        broken.append(flipped(msg, at))
assert len(offsets) == 8
# A very short compressed gap need not imply a small output.
large, _ = stitch([r.randbytes(8192), b"abc" * 22000])
valid.append(large)
print(len(valid), len(broken), sorted(offsets), flush=True)
with tempfile.TemporaryFile() as f:
    for buf in valid + broken:
        f.write(struct.pack("<I", len(buf)) + buf)
    for item in ["stock:stream", *sys.argv[1:]]:
        arm, mode = item.split(":")
        folder = target / arm
        exe = folder / "packet_guard"
        flags = [] if arm == "stock" else ["--cfg", arm]
        if arm == "packetgrid":
            flags.extend(["--cfg", "packet"])
        subprocess.run(
            [
                "rustc",
                "--edition=2021",
                "-O",
                "--extern",
                f"mibz2={folder}/libmibz2_{arm}.rlib",
                *flags,
                here / "packet_guard.rs",
                "-o",
                exe,
            ],
            check=True,
        )
        f.seek(0)
        proc = subprocess.Popen([exe, mode], stdin=f, stdout=subprocess.PIPE)
        digest = hashlib.sha256()
        accepted = errors = 0
        for i, src in enumerate(valid + broken):
            tag, used, n = struct.unpack("<cBI", proc.stdout.read(6))
            data = proc.stdout.read(n)
            assert len(data) == n
            if i < len(valid):
                assert tag == b"O" and data == bz2.decompress(src), (i, mode, tag)
                accepted += used
            errors += tag == b"E"
            digest.update(tag + struct.pack("<I", n))
            digest.update(data)
        assert not proc.stdout.read() and proc.wait() == 0
        print(item, accepted, errors, digest.hexdigest(), flush=True)
        if arm == "stock":
            expected = digest.digest()
        assert expected == digest.digest()
