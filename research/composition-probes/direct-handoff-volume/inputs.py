#!/usr/bin/env python3
"""Make independent raw truth and repeatable public-API challenge streams."""
import argparse
import bz2
import hashlib
from pathlib import Path
import random
import shutil
import struct
import subprocess

GUARDS = ["text", "pattern", "random", "onebyte", "runs", "records"]
PRIMARY = ["wikidata", "wikidata-x4", "wikidata-distinct", "held-256"]
SEED = 261226
MAGIC = bytes.fromhex("314159265359")


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def compressed(corpora, guards, out, stem):
    if stem in GUARDS:
        return guards / f"{stem}.bz2"
    return (out if stem == "held-256" else corpora) / f"{stem}.bz2"


def references(corpora, guards, out, cut):
    out.mkdir(parents=True, exist_ok=True)
    prefix = out / "held-256.bz2"
    if prefix.exists():
        raise FileExistsError(prefix)
    subprocess.run([cut, corpora / "wikidata-distinct.bz2", prefix, "256"], check=True)
    for stem in PRIMARY + GUARDS:
        enc = compressed(corpora, guards, out, stem)
        with bz2.open(enc, "rb") as src, (out / f"{stem}.raw").open("xb") as dst:
            shutil.copyfileobj(src, dst, 1 << 20)


def manifest(corpora, guards, out):
    print("input compressed_bytes decoded_bytes compressed_sha256 libbzip2_sha256")
    for stem in PRIMARY + GUARDS:
        enc = compressed(corpora, guards, out, stem)
        dec = out / f"{stem}.raw"
        print(stem, enc.stat().st_size, dec.stat().st_size, digest(enc), digest(dec))


def mutations(out):
    rng = random.Random(SEED)
    with (out / "wikidata.raw").open("rb") as f:
        wiki = f.read(1_150_000)
    short = bz2.compress(b"bwt seam" + bytes(range(205)))
    tiny = bz2.compress(b"a" * 96 + b"bc" * 32)
    full = bz2.compress(wiki[13:899_990])
    small = bz2.compress(wiki[:110_000], 1)
    several = bz2.compress(wiki, 4)
    periodic = bz2.compress(bytes(range(256)) * 270)
    run = bz2.compress((b"\xff" * 255 + b"bbbccccddddd") * 280)
    empty = bz2.compress(b"")
    seeds = [short, tiny, full, small, several, periodic, run,
             short + empty + full, full + small, tiny + short + run, empty + periodic]
    records = []

    def add(name, data):
        assert len(data) <= 2 << 20
        records.append((name, bytes(data)))

    for d in seeds:
        add("valid", d)
        for i in [0, 1, 3, 4, 9, 10, 14, 17, 20, len(d)-11, len(d)-1]:
            add("cut", d[:i])
        for i in [0, 3, 4, 9, 10, 13, 14, 15, 16, 17, 18, len(d)-10, len(d)-2]:
            for bit in (1, 128):
                add("seam", d[:i] + bytes([d[i] ^ bit]) + d[i+1:])
        add("false-magic", d[:26] + MAGIC + d[26:])
        add("index-too-large", d[:14] + bytes.fromhex("7fffffff") + d[18:])
        add("trailing", d + b"BZh9" + MAGIC + b"oops")
        add("valid-after", d)
    for n in [0, 1, 2, 99, 4097, 16383, 16384, 16385, 32769]:
        add("dense-magic", b"BZh9" + n*MAGIC)
    for i in range(1600):
        d = bytearray(rng.choice(seeds))
        at = rng.randrange(len(d))
        tag = i % 8
        if tag == 0:
            del d[at:]
        elif tag == 1:
            d[at] ^= 1 << rng.randrange(8)
        elif tag == 2:
            stop = at + rng.randrange(1, 65)
            d[at:stop] = bytes([rng.randrange(256)]) * (min(len(d), stop)-at)
        elif tag == 3:
            del d[at]
        elif tag == 4:
            d[at:at] = MAGIC if rng.choice([True, False]) else b"BZh9"
        elif tag == 5:
            d[rng.randrange(4, min(320, len(d)))] ^= 1 << rng.randrange(8)
        elif tag == 6:
            d[at:] = short[rng.randrange(len(short)):]
        else:
            d[10 + rng.randrange(4)] ^= 1 << rng.randrange(8)
        add(f"mutation-{tag}", d)
        if i % 127 == 0:
            add("valid-after", full)
    cases = out / "cases.bin"
    with cases.open("xb") as f, (out / "cases.tsv").open("x") as log:
        for i, (name, d) in enumerate(records):
            f.write(struct.pack("<I", len(d)))
            f.write(d)
            print(i, name, len(d), sep="\t", file=log)
    print("mutation records", len(records), "seed", SEED, "sha256", digest(cases))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("mode", choices=["references", "mutations", "manifest"])
    p.add_argument("out", type=Path)
    p.add_argument("--corpora", type=Path, default=Path("corpora"))
    p.add_argument("--guards", type=Path, default=Path("corpora"))
    p.add_argument("--cut", type=Path, default=Path("target/release/examples/cut"))
    args = p.parse_args()
    if args.mode == "references":
        references(args.corpora, args.guards, args.out, args.cut)
    elif args.mode == "manifest":
        manifest(args.corpora, args.guards, args.out)
    else:
        mutations(args.out)
