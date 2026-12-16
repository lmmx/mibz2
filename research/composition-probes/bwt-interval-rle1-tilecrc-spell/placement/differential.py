"""Exercise errors and refusals in the actual multi-member placement route."""
import bz2
from hashlib import sha256
from pathlib import Path
import random
import subprocess as sp
import sys

from corpus import bits
from measure import ARMS, HERE, OUT, DATA, RESULTS, check, digest, parse, writer


def cases(tiny):
    edge = OUT / "edges"
    sp.run([sys.executable, HERE.parent / "gen_edge.py", edge], check=True)
    for path in sorted((edge / "valid").glob("*.bz2")):
        yield path, digest(path.with_suffix(".raw"))
    for path in sorted((edge / "malformed").glob("*.bz2")):
        yield path, None

    # Keep whole independent samples. A mixed-level tail with budget to
    # spare admits highly compressible standalone blocks through the route.
    rng = random.Random(0x3481_B177)
    if tiny:
        pad = rng.randbytes(210_000)
        tail = bz2.compress(pad, 1)
    else:
        pad = rng.randbytes(2 * 262_144)
        tail = bz2.compress(pad[:262_144], 9) + bz2.compress(pad[262_144:], 9)
    generated = edge / ("mixed" if tiny else "full")
    generated.mkdir(exist_ok=True)
    for path in sorted((edge / "valid").glob("*.bz2")):
        raw = path.with_suffix(".raw").read_bytes()
        p = generated / ("mix_" + path.name)
        p.write_bytes(path.read_bytes() + tail)
        yield p, sha256(raw + pad).hexdigest()

    # The first block expands to 13 bytes, the second to a full block. The CRC
    # of a one-block member equals its block CRC (still encoded MSB-first).
    head = (DATA / "w00.bz2").read_bytes()
    body = bits(int.from_bytes(head, "big"), 8 * len(head))
    marker = bits(0x314159265359, 48)
    if not tiny:
        body = body[:32] + body[body.index(marker, 80):]
    boundary = body.index(marker, 80)
    body = body[:boundary] + bits(0x177245385090, 48) + body[80:112]
    body += "0" * (-len(body) % 8)
    single = int(body, 2).to_bytes(len(body) // 8, "big")
    original = bz2.decompress(single)
    assert len(original) == 13 if tiny else len(original) >= 899_000
    for i in range(14):
        # A count becoming the first byte of another apparent quartet, a
        # primary-cut quartet, near-maximum counts, dense edits, and a
        # long dictionary word. Different levels include seam cases.
        symbols = [
            b"!", b"ZZZZ", b"A" * 70 + b"B" * 4, b"x" * 259,
            b"c" * 257 + b"d" * 258, b"5" * 4098, b"x" * 255 + b"y" * 255,
            bytes(range(256)) + bytes([0]) * 4, b"0000z", b"\0" * 4, b"\xff" * 260,
            b"A" * 69 + b"A" * 4, b'"' * 4 + b"1" * 4, b"0123456789" * 8192,
        ]
        k = symbols[i]
        chunks = [k, original[:180_000], k, original[180_000:700_000], k, original[700_000:], k]
        if i in (8, 9):
            chunks.insert(1, (k + b":") * 5_000)
        raw = b"".join(chunks)
        blob = bz2.compress(raw, 9 if i % 4 else 5)
        p = generated / f"edited_{i:02}.bz2"
        p.write_bytes(blob + tail)
        yield p, sha256(raw + pad).hexdigest()
    p = generated / "original.bz2"
    p.write_bytes(single + tail)
    yield p, sha256(original + pad).hexdigest()

    # Force replay after a *successfully* planned member in all the late
    # cases, changing block/stream CRCs, sequence, selector bits and EOF.
    for i in range(104):
        bad = bytearray(single)
        if i < 16:
            del bad[len(single) - (i + 1):]
        elif i < 32:
            bad[10 + (i - 16) // 4] ^= 1 << (2 * (i % 4))
        elif i < 48:
            bad[-1 - i % 8] ^= 1 << (i % 7)
        elif i < 56:
            bad[14 + i % 4] ^= 1 << (i % 8)
        else:
            bad[rng.randrange(18, len(single) - 10)] ^= 1 << rng.randrange(8)
        # Some damaged streams still decode, e.g. changes to padding.
        # Stock's exact bytes or complete public error decide each one.
        p = generated / f"late_{i:03}.bz2"
        p.write_bytes(tail + single + bytes(bad) if i % 2 else tail + bytes(bad) + single)
        yield p, None

    # A second family of short, independent noisy mutations checks
    # fallback without an already-decoded prefix.
    for i in range(128):
        raw = bytes(rng.randrange(23) for _ in range(100 + i * 13))
        bits_in = bytearray(bz2.compress(raw, 1 + i % 9))
        if i % 4:
            bits_in[rng.randrange(len(bits_in))] ^= 1 << rng.randrange(8)
        else:
            del bits_in[rng.randrange(len(bits_in)):]
        p = generated / f"short_{i:03}.bz2"
        p.write_bytes(bits_in)
        yield p, None


def outcome(arm, path):
    status, h, _ = check(arm, "service", path)
    if status.startswith("error "):
        assert h == sha256(b"").hexdigest()
        return status, "-", "-"
    row = parse(status)
    assert row["api_ns"] == row["wall_ns"] == 0
    return f'ok {row["bytes"]} {row["fold"]} {h}', row["workers"], row["programs"]


def main():
    count = failures = offered = 0
    assert sys.argv[1:] in ([], ["--tiny"])
    tiny = "--tiny" in sys.argv
    table = "differential-small.tsv" if tiny else "differential.tsv"
    with (RESULTS / table).open("x") as f:
        w = writer(f, ["case", "input_sha256", "outcome", *ARMS, "audit_programs"])
        for p, wanted in cases(tiny):
            expected, sw, _ = outcome("S", p)
            row = dict(case=p.stem, input_sha256=digest(p), outcome=expected, S=sw)
            if wanted:
                assert expected.startswith("ok ") and expected.endswith(" " + wanted), p
            for arm in (*ARMS[1:], "Q-audit-dev"):
                answer, width, programs = outcome(arm, p)
                assert answer == expected, (p, arm, expected, answer)
                if arm in ARMS:
                    row[arm] = width
                else:
                    row["audit_programs"] = programs
                    offered += int(programs not in ("-", 0))
            w.writerow(row)
            f.flush()
            failures += expected.startswith("error ")
            count += 1
            if count % 20 == 0:
                print(count, failures, offered, flush=True)
    print(f"Checked {count} streams, {failures} public errors, {offered} successes with new plans")
    assert count == 323 and failures > 220
    assert offered == 0 if tiny else offered >= 8


if __name__ == "__main__":
    main()
