"""Replayable exact malformed differentials. Diagnostic hashes do not decide equality."""
import argparse
import bz2
import collections
import gzip
import hashlib
import json
import os
from pathlib import Path
import random
import shutil
import struct
import subprocess as sp
from build import JCC

HERE = Path(__file__).resolve().parent
SEED = 0x62193BD40
MAGIC = 0x314159265359
END = 0x177245385090
U32 = struct.Struct("<I")
RESULT = struct.Struct("<BI")


def val(data, lo, hi):
    size = hi-lo
    return (int.from_bytes(data[lo//8:(hi+7)//8], "big") >> (-hi % 8)) & ((1 << size)-1)


def markers(data, w):
    for shift in range(8):
        pos = 0
        needle = ((w >> shift) & ((1 << 40)-1)).to_bytes(5, "big")
        while (i := data.find(needle, pos)) >= 0:
            pos = i + 1
            bit = (i-1)*8 + shift
            if bit >= 0 and val(data, bit, bit+48) == w:
                yield bit


def pieces(path, expect, indices):
    data = path.read_bytes()
    starts = sorted(markers(data, MAGIC))
    assert len(starts) == expect
    stops = sorted(starts+list(markers(data, END)))
    for i in indices:
        p = starts[i]
        q = stops[stops.index(p)+1]
        n = q-p
        block = val(data, p, q)
        crc = val(data, p+48, p+80)
        packed = ((block << 80) | (END << 32) | crc) << (-n % 8)
        stream = b"BZh9" + packed.to_bytes((n+87)//8, "big")
        plain = bz2.decompress(stream)
        assert len(plain) > 65536 or (path.stem=="wiki" and i==312 and len(plain)==54), (path, i, len(plain))
        yield path.stem + str(i), (stream, n+32)


def synthetic():
    rng = random.Random(SEED)
    # Quartets straddling word boundaries, many empty byte buckets,
    # exact powers, unequal primary choices and small alphabets.
    data = [
        b"".join(bytes([65+i%7])*(4+i%44) + b"|" + str(i%331).encode() for i in range(10520)),
        b"".join(bytes([i%251, 0, 255, i%7])*8+b"jsonA"*3 for i in range(9011)),
        bytes(rng.randrange(20) for _ in range(90777)),
        b"".join(b'{"id":"Q'+str(i*31).encode()+b'","type":"item","rank":"normal"}\n' for i in range(9700)),
    ]
    for i, raw in enumerate(data):
        stream = bz2.compress(raw)
        p, = markers(stream, END)
        assert bz2.decompress(stream) == raw
        yield f"made{i}", (stream, p)


def change_value(data, pos, width, value):
    buf = bytearray(data)
    for j in range(width):
        bit = pos+j
        mask = 128 >> (bit%8)
        if value >> (width-1-j) & 1:
            buf[bit//8] |= mask
        else:
            buf[bit//8] &= ~mask
    return bytes(buf)


def flip(data, bit):
    return change_value(data, bit, 1, 1-val(data, bit, bit+1))


def cases(fixtures):
    rng = random.Random(SEED)
    for i, (name, (d, end)) in enumerate(fixtures):
        other = fixtures[(i+1)%len(fixtures)][1][0]
        original = val(d, 113, 137)
        # Single, concatenated, leading and trailing valid controls.
        yield name, "valid", d
        yield name, "pair", d+other
        for j in range(9):
            bit = rng.randrange
            p = bit(137, min(end, 137+1536))
            at = bit(20, len(d)-12)
            n = bit(1, min(32, len(d)-at)+1)
            body = bit(137, end)
            where = [0, 3, 4, 12, 18, len(d)-10, len(d)-1,
                     rng.randrange(len(d)), rng.randrange(len(d))][j]
            changed = [0, 1, 65535, 65536, 899998, 899999, 900000, (1<<24)-1, original^bit(1,65536)][j]
            for label, data in [
                ("cut", d[:where]), ("level", d[:3]+bytes([j+48])+d[4:]),
                ("block_magic", flip(d, bit(32,80))), ("crc", flip(d,bit(80,112))),
                ("primary", change_value(d,113,24,changed)), ("tables", flip(d,p)),
                ("payload", flip(d,body)), ("burst", d[:at]+bytes([bit(256)])*n+d[at+n:]),
                ("delete", d[:at]+d[at+1:]), ("insert", d[:at]+b"\xff"+d[at:]),
                ("end", flip(d,bit(end,end+48))), ("combined", flip(d,bit(end+48,end+80))),
                ("tail", flip(d,8*len(d)-1-j%8)),
                ("pair_bad", other+flip(d,bit(80,112))),
                ("randomised_or_primary", flip(d,112+j)),
                ("header", flip(d,bit(32))),
            ]:
                yield name, label, data


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def make(work):
    original = list(pieces(work/"wiki.bz2",431,[1, 54, 270, 312, 313]))
    new = list(pieces(work/"h06.bz2",142,[4, 105]))
    fixtures = original+new+list(synthetic())
    file = work/"faults.bin"
    with file.open("xb") as f, (work/"faults.tsv").open("x") as tab:
        f.write(U32.pack(0))
        for i, (name, label, d) in enumerate(cases(fixtures),1):
            f.write(U32.pack(len(d)))
            f.write(d)
            print(i, name, label, len(d), hashlib.sha256(d).hexdigest(), sep="\t", file=tab)
        f.seek(0)
        f.write(U32.pack(i))
    print(i, digest(file), digest(work/"faults.tsv"))


def build(work, arm, layout):
    name = f"{arm}-whole-{layout}"
    env = os.environ.copy()
    for key in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_BUILD_TARGET_DIR"):
        env.pop(key, None)
    if layout == "J":
        env["RUSTFLAGS"] = JCC
    src = work/"src"/name
    target = work/"build"/name
    shutil.copy(HERE/"faults.rs", src/"examples/strip_faults.rs")
    sp.run(["cargo","build","--locked","--release","--example","strip_faults",
            "--target-dir", target], check=True, cwd=src, env=env)
    exe = work/"bin"/f"{arm}-faults-{layout}"
    shutil.copy(target/"release/examples/strip_faults", exe)
    return exe


def take(reader):
    header = reader.read(RESULT.size)
    if len(header) != RESULT.size:
        raise ValueError("short answer header")
    tag, n = RESULT.unpack(header)
    data = reader.read(n)
    if len(data) != n or tag not in (0, 1):
        raise ValueError("short or unknown answer")
    return header+data


def check(work, arm, layout, out):
    stock = arm == "stock"
    file = work/"faults.bin"
    with file.open("rb") as f:
        total, = U32.unpack(f.read(4))
    meta = [x.split("\t") for x in (work/"faults.tsv").read_text().splitlines()]
    assert total == len(meta)
    exe = work/"bin"/f"{arm}-faults-{layout}"
    raw = work/f"stock-faults-{layout}.gz"
    count = collections.Counter()
    cases_digest = hashlib.sha256()
    detail = work/f"{arm}-faults-{layout}.txt"
    with sp.Popen([exe, file], stdout=sp.PIPE) as child, gzip.open(raw, "xb" if stock else "rb",
         compresslevel=1) as oracle, detail.open("x") as log:
        for i, name, label, _, _ in meta:
            result = take(child.stdout)
            tag, n = RESULT.unpack(result[:5])
            value = result[5:]
            cases_digest.update(result)
            if stock:
                oracle.write(result)
            else:
                expected = take(oracle)
                if result != expected:
                    raise RuntimeError((i,name,label,expected[:96],result[:96]))
            if tag:
                key = "ok"
                shown = f"ok {n} {hashlib.sha256(value).hexdigest()}"
            else:
                shown = value.decode()
                key = shown.split("kind: ")[1].split(",")[0].split(" ")[0]
            if label in ("valid", "pair"):
                assert tag == 1
            elif label in ("crc", "combined", "pair_bad", "primary") and key != "ok":
                assert "block: " in shown and "bit: " in shown
            count[key] += 1
            print(i, name, label, shown, sep="\t", file=log)
        assert child.stdout.read() == b"" and child.wait() == 0
        if not stock:
            assert oracle.read(1) == b""
    record = dict(arm=arm,layout=layout,seed=SEED,cases=total,corpus_sha256=digest(file),
                  binary_sha256=digest(exe),responses_sha256=cases_digest.hexdigest(),
                  detail_sha256=digest(detail),kinds=count)
    out.mkdir(exist_ok=True,parents=True)
    with (out/f"faults-{layout}.json").open("x") as f:
        json.dump(record,f,indent=2,sort_keys=True)
        print(file=f)
    print(record,flush=True)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("work",type=Path)
    p.add_argument("op",choices=["make","build","check"])
    p.add_argument("arm",nargs="?")
    p.add_argument("layout",nargs="?",choices=["D","J"])
    p.add_argument("out",nargs="?",type=Path)
    a = p.parse_args()
    if a.op == "make":
        make(a.work)
    elif a.op == "build":
        build(a.work, a.arm, a.layout)
    else:
        check(a.work, a.arm, a.layout, a.out)
