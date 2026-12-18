"""Make the reviewed inputs and independent reference bytes."""

import bz2
import hashlib
import itertools
import os
import random
import struct
import subprocess
from pathlib import Path

from build import HERE, ROOT, STOCK, TARGET

WIKI = ROOT / "target/simd-cert-2l/corpus"
OUT = TARGET / "data"
LOGS = Path(os.environ.get("MIBZ2_TRANSFER_LOGS", HERE / "logs"))
ARMS = ["vm", "stock", "legacy", "ew", "late", "early"]
RAW = "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf"
X1 = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
X4 = "0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e"
GUARDS = {
    "text": "composition-probes/whole-pool-parallel-copy/text-x8.bz2",
    "runs": "composition-probes/forward-slot4-parity-rescue-i9/corpora/runs.bz2",
    "random": "pooled-division/corpora/random.bz2",
    "records": "pooled-division/corpora/records.bz2",
}


def sample(path):
    return subprocess.check_output(["git", "show", f"{STOCK}:research/{path}"], cwd=ROOT)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def inputs(name):
    if name in ("x4", "x1"):
        packed = "wikidata_x4.bz2" if name == "x4" else "wikidata.bz2"
        return WIKI / packed, WIKI / "wikidata.raw"
    return OUT / (name + ".bz2"), OUT / (name + ".raw")


def fold(raw, copies):
    # Preserve LE64 alignment across copies with a 4-byte partial word.
    if copies == 4:
        assert len(raw) % 8 == 4
        return (2 * fold(raw + raw, 1)) % (1 << 64)
    cut = len(raw) & ~7
    words = struct.iter_unpack("<Q", memoryview(raw)[:cut])
    return (sum(x for x, in words) + sum(raw[cut:])) % (1 << 64)


def malformed(seed_bytes):
    # The first batch has known original plaintext. The rest are compared
    # to the unmodified public decoder including complete errors and offsets.
    rng = random.Random(0xC1005E)
    repeat = bytes(itertools.chain.from_iterable(
        bytes([j % 256]) * (1, 3, 4, 5, 96, 255, 260)[j % 7] for j in range(3_500)))
    text = seed_bytes[:653_210]
    mixed = b"".join(bz2.compress(part, level)
                     for level, part in [(1, text), (3, repeat), (5, b""), (9, text[::-1])])
    valid = [mixed, bz2.compress(b""), bz2.compress(b"x"), bz2.compress(repeat, 1),
             bz2.compress(b"\x00" * 2_000_000)]
    for i in range(18):
        n = 67_854 + rng.randrange(10_000)
        part = bytearray(seed_bytes[i * 40_000:i * 40_000 + n])
        for at in range(5, n - 255, 911 + i):
            size = rng.choice([3, 4, 5, 6, 16, 127, 255])
            part[at:at + size] = bytes([rng.randrange(256)]) * size
        valid.append(bz2.compress(part, i % 9 + 1))
    for i in range(10):
        valid.append(bz2.compress(rng.randbytes(1024 + 95 * i), i % 9 + 1))
    for i in (0, 3, 7):
        valid.append(valid[5 + i] + valid[23] + valid[18 - i] + valid[4])
    probes = [b"", b"BZh", b"BZh0", b"BZhA", b"BZh9", b"BZh11AY&SY" * 30,
              mixed + b"BZh9", mixed + b"trailing", b"junk" + mixed]
    malformed_dir = "composition-probes/fused-adaptive-open-stack/data/malformed/"
    for name in ["control_run3_bad_crc", "direct_run30", "direct_run70",
                 "run30_cross_word", "run30_in_word", "run30_lead"]:
        probes.append(sample(malformed_dir + name + ".bz2"))
    for original in [mixed, valid[5], valid[6], valid[15], valid[-1]]:
        for i in [1, 2, 3, 4, 10, 14, len(original) // 2, len(original) - 1]:
            probes.append(original[:i])
        for i in [3, 4, 6, 10, 11, 13, 14, 15, 17, 20, len(original) - 7,
                  len(original) - 5, len(original) - 2, len(original) - 1]:
            bad = bytearray(original)
            bad[i] ^= 0x80
            probes.append(bytes(bad))
    for _ in range(250):
        bad = bytearray(rng.choice(valid[5:23]))
        for _ in range(rng.randrange(1, 4)):
            bad[rng.randrange(len(bad))] ^= 1 << rng.randrange(8)
        probes.append(bytes(bad))
    with (OUT / "cases.bin").open("wb") as f:
        for data in valid + probes:
            f.write(struct.pack("<I", len(data)))
            f.write(data)
    with (OUT / "valid.bin").open("wb") as f:
        for data in valid:
            dec = bz2.decompress(data)
            f.write(struct.pack("<Q", len(dec)))
            f.write(dec)
    print("cases", len(valid), len(probes), digest((OUT / "cases.bin").read_bytes()))


def metadata(names=None):
    result = {}
    for row in (LOGS / "inputs.txt").read_text().splitlines():
        if not row.startswith("cases "):
            name, _, length, checksum, _, _ = row.split()
            result[name] = (int(length), int(checksum))
    selected = names or ["x1", "x4", *GUARDS]
    assert set(selected) <= set(result)
    assert result["x4"] == (838800784, 8821857777123572288)
    return {name: result[name] for name in selected}


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    LOGS.mkdir(parents=True, exist_ok=True)
    for name in ["x1", "x4", *GUARDS]:
        packed_path, raw_path = inputs(name)
        if name in GUARDS:
            packed_path.write_bytes(sample(GUARDS[name]))
        data = packed_path.read_bytes()
        if name == "x4":
            assert digest(data) == X4 and data == inputs("x1")[0].read_bytes() * 4
            expected = raw_path.read_bytes()
            copies = 4
        else:
            expected = bz2.decompress(data)
            raw_path.write_bytes(expected)
            copies = 1
        if name in ("x1", "x4"):
            assert digest(expected) == RAW
            if name == "x1":
                assert digest(data) == X1
        print(name, len(data), len(expected) * copies, fold(expected, copies),
              digest(data), digest(expected), flush=True)
        del expected
    with inputs("x1")[1].open("rb") as f:
        malformed(f.read(1 << 20))
