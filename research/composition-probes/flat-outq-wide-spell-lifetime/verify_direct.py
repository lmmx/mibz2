"""Differential checks on the exact .31 binaries used by the VM screen."""
import argparse
import bz2
import hashlib
import random
import subprocess
import tempfile

from direct import ARMS, DEST, OUTPUT, WIKI, X4, dump, sha


def dangling():
    """A single-symbol BZh1 block with raw AAAA but no fifth count byte."""
    block = f"{0x314159265359:048b}" + "0" * (32 + 1 + 24)
    alphabet = f"{1 << 11:016b}{1 << 14:016b}"  # in-use groups 4, slot 1
    tables = f"{2:03b}{1:015b}0" + ("00010" + "000") * 2
    data = "01" + "00" + "10"  # RUNB + RUNA = 2 + 2, then EOB
    bits = block + alphabet + tables + data + f"{0x177245385090:048b}" + "0" * 32
    bits += "0" * (-len(bits) % 8)
    return b"BZh1" + int(bits, 2).to_bytes(len(bits) // 8, "big")


def fixtures():
    rng = random.Random(36431)
    text = (b"current quick text\n" * 4352 + b"Z" * 4 + b"x") * 12
    guards = {
        "text": text,
        "records": b"".join(b"row\t" + rng.randbytes(35) + b"\n" for _ in range(4500)),
        "pattern": bytes(range(245)) * 1532,
        "random": rng.randbytes(310000),
        "runs": b"x" * 910000 + b"y" * 130000 + b"z" * 4,
        "signed": (b"01234" + b"x" * 4 + b"01234" + b"y" * 255) * 1200,
        "empty": b"",
    }
    good = {name: bz2.compress(raw, compresslevel=9) for name, raw in guards.items()}
    good["multi"] = good["text"] + bz2.compress(guards["random"], 1) + good["signed"]
    for name in guards:
        assert bz2.decompress(good[name]) == guards[name]

    enc = good["text"]

    def flip(at):
        data = bytearray(enc)
        data[at] ^= 0x80
        return data

    ptr = bytearray(enc)
    ptr[14] |= 0x7f
    ptr[15:17] = b"\xff\xff"
    ptr[17] |= 0x80
    bad = {"empty-input": b"", "header": b"BZh0", "truncated": enc[:-4],
           "block-crc": flip(10), "stream-crc": flip(-3), "orig-ptr": ptr,
           "junk": enc + b"junk", "quartet": dangling(), "second": enc + flip(10)}
    return good, bad


def errors(exe, path, route):
    return subprocess.check_output([exe, path, route, "error"], text=True).strip()


def check(arms):
    good, bad = fixtures()
    reference = DEST / "stock/probe"
    with tempfile.TemporaryDirectory(dir=DEST) as temp:
        from pathlib import Path
        path = Path(temp) / "stream"
        for route in ("service", "native"):
            for name, data in bad.items():
                path.write_bytes(data)
                expect = errors(reference, path, route)
                if name == "quartet":
                    assert "RunUnfinished" in expect, expect
                for arm in arms:
                    actual = errors(DEST / arm / "probe", path, route)
                    assert actual == expect, (arm, name, actual, expect)
                print(route, name, expect, flush=True)
            for name, data in good.items():
                path.write_bytes(data)
                expected = hashlib.sha256(bz2.decompress(data)).hexdigest()
                widths = []
                for arm in arms:
                    digest, counts = dump(DEST / arm / "probe", path, route)
                    assert digest == expected, (arm, name, digest, expected)
                    widths.append(counts["width"])
                assert len(set(widths)) == 1, (route, name, widths)
                print(route, name, expected, widths, flush=True)


def verify_wiki(arms):
    for route, path, width in (("service", X4, 10), ("native", WIKI, 0)):
        for arm in arms:
            exe = DEST / arm / "probe"
            digest, counts = dump(exe, path, route)
            assert digest == OUTPUT[path] and counts["width"] == width, (arm, digest, counts)
            print(route, arm, sha(exe), width, digest, flush=True)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("arms", nargs="+", choices=ARMS)
    args = p.parse_args()
    if not __debug__:
        p.error("Enable assertions")
    check(args.arms)
    verify_wiki(args.arms)
