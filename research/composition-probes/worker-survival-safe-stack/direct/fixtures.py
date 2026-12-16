"""Known-valid streams and named malformed bitfields for both generations."""
import bz2
import hashlib


import struct

from geometry import ROOT, TMP, split

CORPUS = ROOT / "target/simd-cert-2l/corpus"
DATA = TMP / "fixtures"
GUARDS = "text text_x8 runs records pattern random onebyte".split()
LEGACY = GUARDS + ["wikidata", "wikidata_x4"]
EXTRA = ["one_mid", "half", "primitive", "periodic", "mixed"]


def path(label):
    if label in ("train", "held"):
        return TMP / f"{label}.bz2"
    if label in LEGACY:
        return CORPUS / f"{label}.bz2"
    return DATA / f"{label}.bz2"


def ref(label):
    if label in ("wikidata", "wikidata_x4"):
        return CORPUS / "wiki.ref", 1 if label == "wikidata" else 4
    return DATA / f"{label}.ref", 1


def damaged():
    valid = bz2.compress((b"alpha beta zyxwvutsrq " * 1000), compresslevel=9)
    bits = "".join(f"{b:08b}" for b in valid)

    def mutate(offset, value):
        chars = bits[:offset] + value + bits[offset + len(value):]
        return int(chars, 2).to_bytes(len(valid), "big")

    p = 153 + 16 * bits[137:153].count("1")
    groups = int(bits[p:p + 3], 2)
    selectors = int(bits[p + 3:p + 18], 2)
    pos = p + 18
    for _ in range(selectors):
        pos = bits.index("0", pos) + 1
    return {
        "trunc": valid[:-7],
        "crc": mutate(80, str(1 - int(bits[80]))),
        "magic": mutate(32, "00000000"),
        "selector": mutate(p + 18, "1" * groups),
        "code": mutate(pos, "00000"),
        "orig": mutate(113, "1" * 24),
        "trailing": valid + b"garbage",
        "header": b"BZh0" + valid[4:],
        "randomised": mutate(112, "1"),
        "mixed_crc": valid + mutate(80, str(1 - int(bits[80]))),
        "mixed_trunc": valid + valid[:-11],
    }


def prepare():
    DATA.mkdir(exist_ok=True, parents=True)
    split(path("wikidata"))
    wiki = ref("wikidata")[0].read_bytes()
    assert hashlib.sha256(wiki).hexdigest() == "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf"
    assert path("wikidata_x4").read_bytes() == path("wikidata").read_bytes() * 4
    base = bytearray(path("onebyte").read_bytes())
    base[len(base) // 3] ^= 0x55
    path("one_mid").write_bytes(base)
    text = path("text_x8").read_bytes()
    path("half").write_bytes(text[:len(text) // 2])
    # Aperiodic and short-cycle inputs of similar size plus tiny members.
    word = b"aardvark" * 20 + b" bookkeeper " + bytes(range(13, 61))
    path("periodic").write_bytes(bz2.compress(word * 3950))
    path("primitive").write_bytes(bz2.compress(word * 3950 + b"!"))
    path("mixed").write_bytes(
        bz2.compress(b"", 1) + bz2.compress(b"1", 4) +
        path("periodic").read_bytes() + path("records").read_bytes() +
        bz2.compress(b"\0" * 60, 3))
    for label in GUARDS + EXTRA + ["train", "held"]:
        ref(label)[0].write_bytes(bz2.decompress(path(label).read_bytes()))
    assert ref("one_mid")[0].read_bytes() == ref("onebyte")[0].read_bytes()
    assert ref("half")[0].read_bytes() == ref("text")[0].read_bytes() * 4
    assert ref("train")[0].read_bytes() + ref("held")[0].read_bytes() == wiki
    with (DATA / "cases").open("wb") as f:
        for name, b in damaged().items():
            path(name).write_bytes(b)
            f.write(struct.pack("<I", len(b)) + b)
        for name in EXTRA:
            b = path(name).read_bytes()
            f.write(struct.pack("<I", len(b)) + b)
        raw = path("primitive").read_bytes()
        for i in range(0, len(raw), max(1, len(raw) // 37)):
            for b in (raw[:i], raw[:i] + bytes([raw[i] ^ (1 << (i % 8))]) + raw[i + 1:]):
                f.write(struct.pack("<I", len(b)) + b)


if __name__ == "__main__":
    prepare()
