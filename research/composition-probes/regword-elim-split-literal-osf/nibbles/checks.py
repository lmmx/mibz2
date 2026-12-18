"""Construct deterministic controls and compare the exact observable outcomes."""
import bz2
import hashlib
import random
import subprocess
import sys

from stage import OUT, ROOT

C = ROOT / "corpora"
G = OUT / "checks"


def write(label, compressed, expected=None):
    base = G / label
    base.with_suffix(".bz2").write_bytes(compressed)
    if expected is not None:
        assert bz2.decompress(compressed) == expected
        base.with_suffix(".raw").write_bytes(expected)
    return base


def fixtures():
    G.mkdir(parents=True, exist_ok=True)
    rand = random.Random(0xABE11417)
    cases = {}
    source = {
        "empty": b"",
        "byte": b"X",
        "periodic": bytes(range(32)) * 29000,
        "spiral": b"ac" * 32100 + b"abb" * 15000 + b"abc" * 15000,
        "dense": rand.randbytes(917100),
        "binary": bytes(rand.getrandbits(1) for _ in range(523811)),
        "rle": b"".join(bytes([i % 256]) * (i % 341 + 1) for i in range(17003)),
        "fill": b"\xfa" * 1111111,
    }
    for label, raw in source.items():
        cases[label] = write(label, bz2.compress(raw), raw)
    mixed = b"".join(path.with_suffix(".bz2").read_bytes() for path in cases.values())
    cases["mixed"] = write("mixed", mixed, b"".join(source.values()))
    train = (C / "train.bz2").read_bytes()
    cases["train"] = C / "train"
    one = (ROOT / "target/framed/w00.blocks.bz2").read_bytes()
    for i, at in enumerate([0, 1, 10, len(one) // 3, len(one) - 1, len(train) - 2]):
        cases[f"cut{i}"] = write(f"cut{i}", train[:at])
    # Segmented block CRC, combined CRC, headers, random bit damage, next stream.
    for i, at in enumerate([0, 3, 7, 10, 16, 19, 3117, 24324, len(one) - 2, len(one) + 11]):
        broken = bytearray(train)
        broken[at] ^= 1 << (i % 8)
        cases[f"flip{i}"] = write(f"flip{i}", broken)
    return cases


def check(binary, label, path):
    command = [OUT / binary / "run", path.with_suffix(".bz2"), "10"]
    raw = path.with_suffix(".raw")
    if raw.exists():
        command.append(raw)
    run = subprocess.run(command, capture_output=True, encoding="utf8")
    if run.returncode:
        print(binary, label, run.returncode, run.stderr, file=sys.stderr)
        run.check_returncode()
    fields = run.stdout.strip().split("\t")
    if fields[0] == "ok":
        assert raw.exists() and int(fields[3]) == raw.stat().st_size
        return ("ok", fields[3], fields[5])
    assert fields[0] == "error" and not raw.exists(), (binary, label, fields)
    return tuple(fields)


if __name__ == "__main__":
    cases = fixtures()
    print("case\tsha256\tresult\tvalue\tchecksum\tmatched")
    for key, path in cases.items():
        result = [check(binary, key, path) for binary in sys.argv[1:]]
        assert result and all(row == result[0] for row in result), (key, result)
        pin = hashlib.sha256(path.with_suffix(".bz2").read_bytes()).hexdigest()
        print(key, pin, *result[0], *([""] * (3 - len(result[0]))),
              ",".join(sys.argv[1:]), sep="\t", flush=True)
