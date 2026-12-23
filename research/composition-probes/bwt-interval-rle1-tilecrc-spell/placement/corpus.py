"""Rebuild the exact compressed test streams using the pinned original windows."""
import bz2
import hashlib
import json
from pathlib import Path
import re
from subprocess import check_output

ROOT = Path(__file__).resolve().parents[4]
DATA = ROOT / "target" / "interval-placement" / "data"
REV = "a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a"
PROBE = ROOT / "research" / "composition-probes"
X4 = "0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e"
RAW = "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def bits(value, n):
    return format(value, f"0{n}b")


def whole_blocks(window):
    # Offsets in the original stream need not be byte aligned.
    data = bits(int.from_bytes(window, "big"), len(window) * 8)
    marker, end = bits(0x314159265359, 48), bits(0x177245385090, 48)
    boundaries = list(re.finditer(marker + "|" + end, data))
    blocks = [data[a.start() : b.start()] for a, b in zip(boundaries, boundaries[1:]) if a[0] == marker]
    crc = 0
    for block in blocks:
        crc = ((crc << 1) & 0xffffffff) ^ (crc >> 31) ^ int(block[48:80], 2)
    stream = "".join(blocks) + end + bits(crc, 32)
    stream += "0" * (-len(stream) % 8)
    return b"BZh9" + int(stream, 2).to_bytes(len(stream) // 8, "big")


def make():
    spec = json.loads((ROOT / "bench/wikidata.json").read_text())
    DATA.mkdir(exist_ok=True, parents=True)
    wiki = bytearray()
    for w in spec["windows"]:
        window = check_output(["git", "show", f"{REV}:{spec['windows_dir']}/{w['name']}.bin"], cwd=ROOT)
        assert digest(window) == w["sha256"]
        stream = whole_blocks(window)
        (DATA / f"{w['name']}.bz2").write_bytes(stream)
        wiki.extend(stream)
    assert digest(wiki) == spec["corpus_sha256"]
    assert digest(wiki * 4) == X4
    raw = bz2.decompress(wiki)
    assert digest(raw) == RAW
    (DATA / "wiki.raw").write_bytes(raw)
    for name, count in [("wiki", 1), ("wiki4", 4), ("text", 8), ("runs", 1),
                        ("pattern", 1), ("random", 1), ("records", 1)]:
        if name.startswith("wiki"):
            compressed = wiki
        else:
            directory = (ROOT / "research/pooled-division" if name in ("random", "records")
                         else PROBE / "forward-slot4-parity-rescue-i9")
            compressed = (directory / f"corpora/{name}.bz2").read_bytes()
            raw = bz2.decompress(compressed)
        (DATA / f"{name}.bz2").write_bytes(compressed * count)
        h = hashlib.sha256()
        for _ in range(count):
            h.update(raw)
        print(name, len(compressed) * count, digest(compressed * count), len(raw) * count, h.hexdigest())


if __name__ == "__main__":
    make()
