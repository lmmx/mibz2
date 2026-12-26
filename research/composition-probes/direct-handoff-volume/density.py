#!/usr/bin/env python3
"""Deterministic valid and damaged streams for the S overlap contract."""

import argparse
import bz2
import csv
import hashlib
import re
import struct
import subprocess
from collections import Counter
from fractions import Fraction as F
from itertools import product
from pathlib import Path
from random import Random

import local
import read_s
from inputs import digest

LEVELS = (1, 4, 9)
FAMILIES = {
    "one_two": (1, 2),
    "two_three": (2, 3),
    "four_five": (4, 5),
    "one_long": (1, 17),
    "no_repeat": (1, 1),
}
COLUMNS = "id family alphabet q level offset compressed raw rle_rows sha_compressed sha_raw".split()


def grid():
    """Interleave repeat families, levels and alphabets, alternating sparse and dense tails."""
    for q, which, level, name in product(
        (6, 250, 12, 244, 24, 232, 48, 208), range(2), LEVELS, FAMILIES
    ):
        yield name, 31 if which else (3 if name == "no_repeat" else 2), q, level


def member(i, name, size, q, level):
    """No adjacent runs share a byte. No run exceeds the single RLE1 record limit."""
    n = level * 100_000 - 1024
    rng = Random(0xD3102600 + i)
    digits = rng.randbytes(n)
    a = 0
    raw = bytearray()
    if name == "no_repeat":
        for v in digits:
            raw.append(a)
            a = (a + 1 + (v < q)) % size
        return bytes(raw), n
    widths = FAMILIES[name]
    choices = [(w if w < 4 else 5, [bytes([j]) * w for j in range(size)]) for w in widths]
    used = 0
    for v in digits:
        cost, by_letter = choices[v < q]
        if used + cost > n:
            break
        raw.extend(by_letter[a])
        used += cost
        a = (a + 1) % size
    assert n - 4 <= used <= n and len(raw) > 0
    return bytes(raw), used


def mutations(z):
    """Separate stored block CRC, end of stream, payload and next header failures."""
    for at in (10, None, len(z) // 2, -1):
        if at is None:
            yield z[:-8]
        elif at < 0:
            yield z + b"BZh0" + z[4:10]
        else:
            yield z[:at] + bytes([z[at] ^ 1]) + z[at + 1 :]


def sha(data):
    """SHA-256 for one member."""
    return hashlib.sha256(data).hexdigest()


def generate(folder):
    """Persist the exact order. Keep even the cases outside the target route."""
    data = folder / "inputs"
    data.mkdir(parents=True)
    with (
        (data / "cells.tsv").open("x") as f,
        (data / "density.bz2").open("xb") as enc,
        (data / "density.raw").open("xb") as dec,
        (data / "cases.bin").open("xb") as cases,
    ):
        wr = csv.writer(f, delimiter="\t", lineterminator="\n")
        wr.writerow(COLUMNS)
        assert len(set(grid())) == 240
        for i, spec in enumerate(grid()):
            raw, rows = member(i, *spec)
            z = bz2.compress(raw, compresslevel=spec[-1])
            assert z[:10] == b"BZh" + str(spec[-1]).encode() + b"1AY&SY"
            check = bz2.BZ2Decompressor()
            assert check.decompress(z) == raw and check.eof and not check.unused_data
            wr.writerow([i, *spec, enc.tell(), len(z), len(raw), rows, sha(z), sha(raw)])
            dec.write(raw)
            enc.write(z)
            for damaged in mutations(z):
                assert len(damaged) <= 2 << 20
                cases.write(struct.pack("<I", len(damaged)))
                cases.write(damaged)
            if i % 15 == 14:
                f.flush()
                print("members", i + 1, "compressed", enc.tell(), "raw", dec.tell(), flush=True)


def manifest(folder):
    """Confirm each input, index, size and hash independently of the audit build."""
    data = folder / "inputs"
    with (data / "cells.tsv").open() as f:
        cells = list(csv.DictReader(f, delimiter="\t"))
    assert len(cells) == 240
    with (
        (data / "density.bz2").open("rb") as z,
        (data / "density.raw").open("rb") as plain,
        (data / "cases.bin").open("rb") as cases,
    ):
        for i, (cell, (name, size, q, level)) in enumerate(zip(cells, grid(), strict=True)):
            assert (i, name, size, q, level) == (
                int(cell["id"]),
                cell["family"],
                int(cell["alphabet"]),
                int(cell["q"]),
                int(cell["level"]),
            )
            assert z.tell() == int(cell["offset"])
            frame = z.read(int(cell["compressed"]))
            raw = plain.read(int(cell["raw"]))
            assert sha(frame) == cell["sha_compressed"] and sha(raw) == cell["sha_raw"]
            assert frame[:10] == b"BZh" + str(level).encode() + b"1AY&SY"
            assert len(raw) == int(cell["raw"]) and len(frame) == int(cell["compressed"])
            for example in mutations(frame):
                assert struct.unpack("<I", cases.read(4)) == (len(example),)
                assert cases.read(len(example)) == example
        assert not any(f.read(1) for f in (z, plain, cases))
    return cells


MODES = ("1", "8", "10", "20", "force", "grow", "limit")


def trial(root, phase):
    """Launch only the original audited or public binaries. Never overwrite an observation."""
    folder = root / "density"
    data = folder / "inputs"
    manifest(folder)
    for layout, arm in product(local.LAYOUTS, ["s", "base"]):
        print(phase, layout, arm, flush=True)
        kind = "audit" if phase == "audit" else "bare"
        exe = local.driver(root, kind, arm, layout)
        args = [data / "density.bz2", data / "density.raw"]
        group = {"audit": "blocks", "public": "valid", "mutants": "errors"}[phase]
        out = folder / "out" / f"{group}-{layout}"
        out.mkdir(exist_ok=True, parents=True)
        if phase == "public":
            args = ["valid", *args, *MODES]
        if phase == "mutants":
            args = ["mutants", data / "cases.bin", out / f"{arm}.raw"]
        target = out / (arm if phase == "mutants" else f"density-{arm}")
        with target.open("x") as f:
            subprocess.run([exe, *args], stdout=f, check=True)


def check_public(folder):
    """Read each outcome and byte-compare success streams, including any odd mutations."""
    out = folder / "out"
    size = (folder / "inputs/density.raw").stat().st_size
    paths = ("shaped", "shaped", "eligible", "eligible", "forced", "forced", "refused")
    control = out / "errors-default/base"
    public = out / "valid-default/density-base"
    assert public.read_text().splitlines() == [
        f"density.bz2 {m} {way} {size}" for m, way in zip(MODES, paths, strict=True)
    ]
    for layout, arm in product(local.LAYOUTS, local.ARMS):
        read_s.match(public, out / f"valid-{layout}/density-{arm}")
        for ext in ("", ".raw"):
            read_s.match(Path(str(control) + ext), out / f"errors-{layout}/{arm}{ext}")
    lines = control.read_text().splitlines()
    assert len(lines) == 960
    types = ["crc", "truncated", "payload", "header"]
    kinds = Counter()
    encoded = (folder / "inputs/density.bz2").read_bytes()
    cells = manifest(folder)
    with control.with_suffix(".raw").open("rb") as f:
        for i, s in enumerate(lines):
            j, state, k, *more = s.split()
            assert i == int(j)
            if state == "ok":
                assert not more
                n = int(k)
                assert struct.unpack("<Q", f.read(8)) == (n,) and len(f.read(n)) == n
            else:
                assert state == "error"
                assert all(re.fullmatch(r"(?:None|Some\(\d+\))", v) for v in more[-2:])
                if k == "BlockCrc":
                    detail = re.fullmatch(
                        r"\{ stored: (\d+), computed: (\d+) \}", " ".join(more[:-2])
                    )
                    assert detail
                    stored, computed = map(int, detail.groups())
                    assert stored != computed and more[-2:] == ["Some(0)", "Some(32)"]
                    at = int(cells[i // 4]["offset"]) + 10
                    crc = int.from_bytes(encoded[at : at + 4], "big")
                    assert stored == (crc ^ (1 << 24) if i % 4 == 0 else crc)
                    if i % 4 == 0:
                        assert crc == computed
                else:
                    assert len(more) == 2
            kinds[types[i % 4], state, k if state == "error" else "-"] += 1
        assert not f.read(1)
    errors = sum(count for (_, state, _), count in kinds.items() if state == "error")
    crc = sum(
        count for (name, state, _), count in kinds.items() if name == "crc" and state == "error"
    )
    print("public", len(MODES), size, digest(public))
    print(
        "mutations",
        len(lines),
        errors,
        "errors",
        digest(control),
        digest(control.with_suffix(".raw")),
    )
    for key, n in sorted(kinds.items()):
        print("case", *key, n)
    return errors, crc


def rate(g, num, den):
    """Keep zero denominators and tied extrema visible."""
    ratio = [(F(r[num], r[den]), r["block"]) for r in g if r[den]]
    agg = read_s.group(g) if g else Counter()
    if not ratio:
        print("ratio", num, den, "undefined", len(g))
        return
    print(
        "ratio",
        num,
        den,
        "undefined",
        len(g) - len(ratio),
        "sum",
        agg[num],
        agg[den],
        f"{agg[num] / agg[den]:.7f}",
    )
    for tag, fn in [("min", min), ("max", max)]:
        v = fn(r for r, i in ratio)
        print(tag, num, str(v), f"{float(v):.7f}", *(i for r, i in ratio if r == v))


def test(label, passed):
    """Record forecasts independently from the hard correctness checks."""
    print("decision", label, "met" if passed else "miss")


def report(rows, cells):
    """Summarize every family with no imputation for declined members."""
    seen = {r["block"] for r in rows if r["recovered"]}

    def select(test):
        return [r for r, c in zip(rows, cells, strict=True) if r["recovered"] and test(c)]

    group = select(lambda c: True)
    print("eligible", len(group), "of", len(cells))
    for name in [*FAMILIES, "all"]:
        g = select(lambda c: name == "all" or c["family"] == name)
        print("family", name, len(g), Counter(r["route"] for r in g))
        rate(g, "aa", "bands")
        rate(g, "keys", "baseline_keys")
    for field in ("level", "alphabet", "q"):
        print(field, sorted(Counter(c[field] for i, c in enumerate(cells) if i in seen).items()))

    test("reach", 50 <= len(group) <= 180)
    for level in LEVELS:
        test(f"level_{level}", select(lambda c: int(c["level"]) == level))
    for size in (2, 31):
        test(
            f"repeat_{size}",
            select(lambda c: int(c["alphabet"]) == size and c["family"] != "no_repeat"),
        )
    for family in ("one_two", "two_three"):
        test(family, select(lambda c: c["family"] == family))
    test("over_quarter", any(r["bands"] > 0 and 4 * r["aa"] > r["bands"] for r in group))
    test(
        "over_half",
        any(r["baseline_keys"] > 0 and 2 * r["keys"] > r["baseline_keys"] for r in group),
    )
    test(
        "within_110",
        any(r["baseline_keys"] for r in group)
        and all(10 * r["keys"] <= 11 * r["baseline_keys"] for r in group if r["baseline_keys"]),
    )
    test("empty", any(r["aa"] == 0 for r in select(lambda c: c["family"] == "no_repeat")))


def verify(folder):
    """Cross-check original stable columns, independent frame boundaries, CRCs and outputs."""
    data = folder / "inputs"
    cells = manifest(folder)
    for name in ("cases.bin", "cells.tsv", "density.bz2", "density.raw"):
        f = data / name
        print("input", f.name, f.stat().st_size, digest(f))
    rows = read_s.pair(folder / "out", "density", local.LAYOUTS)
    assert len(rows) == len(cells) == 240
    z = (data / "density.bz2").read_bytes()
    with (folder / "density-blocks.tsv").open("w") as f:
        writer = csv.writer(f, delimiter="\t", lineterminator="\n")
        extra = [
            "end",
            "crc",
            "route",
            "ranks",
            "links",
            "bands",
            "baseline_keys",
            "aa",
            "chunk_cross",
            "epoch_cross",
            "recovered",
            "keys",
            "probes",
        ]
        writer.writerow([*COLUMNS, *extra])
        for i, (r, c) in enumerate(zip(rows, cells, strict=True)):
            at = int(c["offset"])
            end = at + int(c["compressed"])
            assert i == r["block"] and 8 * at + 32 == r["bit"]
            assert r["level"] == int(c["level"]) and r["len"] == int(c["raw"])
            assert z[at + 10 : at + 14].hex() == r["crc"]
            tail = 8 * end - r["end"]
            assert 80 <= tail <= 87
            terminal = (int.from_bytes(z[end - 11 : end], "big") >> (tail - 80)) & ((1 << 80) - 1)
            assert terminal == ((0x177245385090 << 32) | int(r["crc"], 16))
            writer.writerow([*(c[key] for key in COLUMNS), *(r[key] for key in extra)])
    print("manifest", digest(folder / "density-blocks.tsv"))
    report(rows, cells)
    errors, crc = check_public(folder)
    test("errors", errors >= 900)
    test("crc", crc == 240)


def main():
    """Use the original S staging root as the only path argument."""
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("root", type=Path)
    ap.add_argument("phase", choices=["generate", "audit", "public", "mutants", "verify"])
    a = ap.parse_args()
    root = a.root.resolve()
    if a.phase == "generate":
        generate(root / "density")
    elif a.phase == "verify":
        verify(root / "density")
    else:
        trial(root, a.phase)


if __name__ == "__main__":
    assert __debug__
    main()
