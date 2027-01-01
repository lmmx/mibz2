"""Rebuild the CC0 cells from immutable git objects and check with libbzip2."""
import bz2
import hashlib
import json
from pathlib import Path
import subprocess
import sys

DATA = "21f17ee6f953542e4b5af5fb3642739f47c90245"
BASE = "139e39d32f452fc86df4fcc0b93f2b9b2301da32"
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]


def read(rev, p):
    return subprocess.check_output(["git", "show", rev + ":" + p], cwd=ROOT)


def digest(d):
    return hashlib.sha256(d).hexdigest()


def blocks(src, limit=None, skip=0):
    # As in build_corpus_v7.py. Only for these pinned windows, with the
    # bzip2 verifier, not a general marker finder. Slice bits per block.
    cuts = []
    for mark, is_block in ((0x314159265359, True), (0x177245385090, False)):
        for off in range(8):
            tag = (mark << (8 - off)).to_bytes(7, "big")[1:6]
            pos = 0
            while (pos := src.find(tag, pos + 1)) >= 0:
                bits = int.from_bytes(src[pos - 1:pos + 6], "big")
                if bits >> (8 - off) & ((1 << 48) - 1) == mark:
                    cuts.append(((pos - 1) * 8 + off, is_block))
    cuts.sort()
    cuts = cuts[skip:]
    if limit is not None:
        assert all(x[1] for x in cuts[:limit]) and len(cuts) > limit
        cuts = cuts[:limit + 1]
    out, pending, width, combined = bytearray(b"BZh9"), 0, 0, 0

    def put(v, size):
        nonlocal pending, width
        pending = (pending << size) | v
        width += size
        rem = width % 8
        out.extend((pending >> rem).to_bytes(width // 8, "big"))
        pending &= (1 << rem) - 1
        width = rem

    for (i, keep), (j, _) in zip(cuts, cuts[1:]):
        if keep:
            n = j - i
            value = int.from_bytes(src[i // 8:(j + 7) // 8], "big")
            value = (value >> (-j % 8)) & ((1 << n) - 1)
            crc = (value >> (n - 80)) & 0xffffffff
            combined = (((combined << 1) | (combined >> 31)) ^ crc) & 0xffffffff
            put(value, n)
    put(0x177245385090, 48)
    put(combined, 32)
    put(0, -width % 8)
    return bytes(out)


ledger = {}


def save(name, enc, want=None, raw=None):
    if want is not None:
        assert digest(enc) == want
    (OUT / (name + ".bz2")).write_bytes(enc)
    if raw is None:
        raw = bz2.decompress(enc)
    (OUT / (name + ".raw")).write_bytes(raw)
    ledger[name] = [len(enc), digest(enc), len(raw), digest(raw)]
    print(name, *ledger[name], flush=True)
    return raw


if __name__ == "__main__":
    OUT = Path(sys.argv[1])
    OUT.mkdir(parents=True, exist_ok=True)
    spec = json.loads(read(BASE, "bench/wikidata.json"))
    streams = []
    for w in spec["windows"]:
        b = read(DATA, spec["windows_dir"] + "/" + w["name"] + ".bin")
        assert digest(b) == w["sha256"]
        streams.append(blocks(b))
    wiki = b"".join(streams)
    text = save("wiki", wiki, spec["corpus_sha256"])
    assert len(text) == spec["decoded_bytes"]
    save("x4", wiki * 4, "0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e", text * 4)
    del text
    for n in ("pattern", "runs", "text", "random", "records", "onebyte"):
        sub = ("pooled-division" if n in ("random", "records") else
               "composition-probes/middle-workers-open" if n == "onebyte" else
               "composition-probes/forward-slot4-parity-rescue-i9")
        folder = "/" if n == "onebyte" else "/corpora/"
        save(n, read(BASE, "research/" + sub + folder + n + ".bz2"))
    spec = json.loads(read(DATA, "prefix/wikidata-20261214/wikidata-distinct.json"))
    for i in (6, 0, 4):
        w = spec["chunks"][i]
        b = read(DATA, spec["chunks_dir"] + "/" + w["name"] + ".bin")
        assert digest(b) == w["sha256"]
        if i == 6:
            save("h06", blocks(b[:12 << 20]), "0b33ed223416946cc086ec44be91cea7acc9a8afa1aa119670ea6d884bc7ee69")
        else:
            save(w["name"], blocks(b))
    manifest = json.dumps(ledger, indent=2, sort_keys=True) + "\n"
    (OUT / "files.json").write_text(manifest)
    if (HERE / "files.json").exists():
        assert manifest == (HERE / "files.json").read_text()
