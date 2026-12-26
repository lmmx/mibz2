"""Deterministic valid controls and malformed bitstreams for driver comparison."""
import argparse
import bz2
import hashlib
import json
import random
import subprocess

from check import C07
from control import rows
from lab import HOME, WIKI, digest, run

END = 0x177245385090
BLOCK = 0x314159265359


def select(corpus, index):
    """One genuine block with the correct newly framed stream footer."""
    path = HOME / (corpus+".bz2")
    assert digest(path) == (WIKI if corpus=="wikidata" else C07)
    row = next(x for x in rows(corpus) if x["open"] == index)
    begin, stop = row["bit"], row["end_bit"]
    with path.open("rb") as f:
        f.seek(begin//8)
        raw = f.read((stop+7)//8-begin//8)
    n = stop-begin
    payload = (int.from_bytes(raw, "big") >> (-stop%8)) & ((1 << n)-1)
    assert payload >> (n-48) == BLOCK
    footer = (END << 32) | row["crc"]
    bits = (payload << 80) | footer
    data = b"BZh9" + (bits << (-n%8)).to_bytes((n+87)//8, "big")
    with path.with_suffix(".raw").open("rb") as f:
        f.seek(row["start"])
        assert bz2.decompress(data) == f.read(row["bytes"])
    return data, 32+n


def flip(src, bit):
    assert 0 <= bit < len(src)*8
    b = bytearray(src)
    b[bit//8] ^= 128 >> (bit%8)
    return bytes(b)


def set_field(data, start, length, v):
    buf = bytearray(data)
    for i in range(length):
        idx, off = divmod(start+i,8)
        mask = 128 >> off
        buf[idx] = (buf[idx] & ~mask) | (mask if v >> (length-1-i) & 1 else 0)
    return bytes(buf)


def make():
    root = HOME / "cases"
    root.mkdir(parents=True,exist_ok=True)
    entries = {}
    def add(name, data):
        assert name not in entries
        path = root / name
        path.write_bytes(data)
        entries[name] = digest(path)

    rand = random.Random(0x5E771ED)
    controls = [
        b"", b"A", b"aaa", b"aaaa", b"a"*255, b"\0"*131117,
        b"\xff"*1070003, bytes(range(256))*19,
        b"e"*257+b"f"*258+b"x"*259+b"z"*260,
        b"abcabc9999zz\0"*9101, rand.randbytes(32769),
        b"".join(bytes([i])*n for i in range(256) for n in (1,3,4,5,254,255,256,257,258)),
    ]
    for i, raw in enumerate(controls):
        data = bz2.compress(raw, 1+i%9)
        assert bz2.decompress(data)==raw
        add(f"valid-synthetic-{i:02}",data)
    tiny = bz2.compress(b"control")
    for i,bad in enumerate([b"",b"B",b"BZ",b"BZh",b"BZh0",b"BZh:",
                            b"bZh9", b"BZ0", b"xyz", bytes(48), tiny+b"!", tiny+b"BZh0"]):
        add(f"header-{i:02}",bad)
    for i in range(1,len(tiny)):
        add(f"tiny-stop-{i:02}",tiny[:i])
    for key, op in [("wikidata",1),("wikidata",117),("wikidata",118),("wikidata",233),
                    ("c07",1), ("c07",358)]:
        name = f"{key}-{op:03}"
        src,end = select(key,op)
        add("budget-"+name,src)
        add("valid-joined-"+name,tiny+src+src+tiny)
        for j,off in enumerate((0,15,31,32,79,80,111,112,113,136,137,152,153,217,320,
                                end-1,end,end+47,end+48,end+79)):
            add(f"bit-{name}-{j:02}",flip(src,off))
        for j,off in enumerate((10,14,18,26,51,len(src)//2,end//8-1,len(src)-10,len(src)-1)):
            add(f"stop-{name}-{j:02}",src[:off])
        for j,v in enumerate([0,899999,900000,(1<<24)-1]):
            add(f"ptr-{name}-{j}",set_field(src,113,24,v))
        # The symbol bitmap is followed by 16 bits for each set group.
        flags = (int.from_bytes(src[17:20],"big") >> 7)&65535
        trees = 153+16*flags.bit_count()
        add(f"empty-map-{name}",set_field(src,137,16,0))
        for j,v in enumerate((0,1,7)):
            add(f"trees-{name}-{j}",set_field(src,trees,3,v))
        for j,v in enumerate((0,32767)):
            add(f"selectors-{name}-{j}",set_field(src,trees+3,15,v))
        add("chain-crc-"+name,tiny+src+flip(src,80))
        add("chain-bad-"+name,src+tiny[:-3])
        add("extra-magic-"+name,set_field(src,end//2,48,BLOCK))
        for j in range(16):
            add(f"payload-{name}-{j:02}",flip(src,rand.randrange(trees+18,end)))
    (root/"cases.txt").write_text("".join(k+"\n" for k in entries))
    digest_list=hashlib.sha256(json.dumps(entries,sort_keys=True).encode()).hexdigest()
    print("case inventory",len(entries),digest_list)
    return root


def compare(exe, dest):
    dest.parent.mkdir(exist_ok=True)
    out = run(exe, "cases", HOME/"cases", dest, stdout=subprocess.PIPE).stdout.decode().strip()
    return out, digest(dest)


def suite(arms, pairs, layouts):
    from stage import tree
    previous = None
    for pair in pairs:
        for layout in layouts:
            for arm in arms:
                name = f"check-{arm}-{pair}-{layout}"
                src = tree(arm, "verify", pair=="portable")
                exe = src / f"target-{pair}-{layout}/release/sq_driver"
                dest = HOME / name / "cases.tsv"
                result, key = compare(exe, dest)
                print(name, digest(exe), result, key, flush=True)
                data = dest.read_bytes()
                if previous is not None:
                    assert data == previous
                previous = data


if __name__ == "__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--test",action="store_true")
    p.add_argument("--arm",nargs="+",default=["control","J129","W65"])
    p.add_argument("--pair",nargs="+",default=["aot","portable"])
    p.add_argument("--layout",nargs="+",default=["D","J"])
    args=p.parse_args()
    if args.test:
        suite(args.arm,args.pair,args.layout)
    else:
        make()
