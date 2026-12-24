"""Build bzip2 blocks from a chosen last column, without requiring a single cycle."""
import bz2
import hashlib
from pathlib import Path
import sys


def crc(data):
    # bzip2's unreflected CRC-32. A one-block stream has the same combined CRC.
    c = 0xFFFFFFFF
    for x in data:
        c ^= x << 24
        for _ in range(8):
            c = ((c << 1) & 0xFFFFFFFF) ^ (0x04C11DB7 if c >> 31 else 0)
    return ~c & 0xFFFFFFFF


def pack(last, p, checksum, stream_checksum=None):
    # Two identical, complete canonical Huffman trees. A fresh MTF list per block.
    alphabet = sorted(set(last))
    order = alphabet[:]
    codes = []
    zeros = 0
    for x in [*last, None]:
        if x == order[0]:
            zeros += 1
            continue
        while zeros:
            zeros -= 1
            codes.append(zeros & 1)
            zeros >>= 1
        if x is not None:
            i = order.index(x)
            order.insert(0, order.pop(i))
            codes.append(i + 1)
    codes.append(len(order) + 1)
    parts = []
    def put(x, n):
        assert 0 <= x < (1 << n)
        parts.append(format(x, f"0{n}b"))
    put(0x314159265359, 48)
    put(checksum, 32)
    put(0, 1)
    put(p, 24)
    groups = sorted({x // 16 for x in alphabet})
    for g in range(16):
        put(int(g in groups), 1)
    for g in groups:
        for i in range(16):
            put(int(g * 16 + i in alphabet), 1)
    put(2, 3)
    selectors = (len(codes) + 49) // 50
    put(selectors, 15)
    put(0, selectors)
    size = len(order) + 2
    width = (size - 1).bit_length()
    short = (1 << width) - size
    lens = [width - 1] * short + [width] * (size - short)
    for _ in range(2):
        cur = lens[0]
        put(cur, 5)
        for k in lens:
            if k > cur:
                put(2, 2)
                cur += 1
            put(0, 1)
    for c in codes:
        put(c if c < short else c + short, lens[c])
    put(0x177245385090, 48)
    put(checksum if stream_checksum is None else stream_checksum, 32)
    body = "".join(parts)
    body += "0" * (-len(body) % 8)
    return b"BZh9" + int(body, 2).to_bytes(len(body) // 8, "big")


def periodic(word, n, copies=1):
    # Repeat each sorted rotation 'copies' times, then insert a disjoint
    # fixed-point suffix. The marked orbit still spells the chosen word.
    rotation = sorted(range(len(word)), key=lambda i: word[i:] + word[:i])
    assert n >= copies * len(word) and max(word) < 255
    last = b"".join(bytes([word[i - 1]]) * copies for i in rotation)
    return last.ljust(n, b"\xff"), (rotation.index(0) + 1) * copies - 1


def reference(last, p):
    psi = sorted(range(len(last)), key=last.__getitem__)
    x = p
    pre = bytearray()
    for _ in last:
        x = psi[x]
        pre.append(last[x])
    out = bytearray()
    i = 0
    while i < len(pre):
        c = pre[i]
        if pre[i:i+4] == bytes([c]) * 4:
            if i + 4 == len(pre):
                return x, None
            out.extend(bytes([c]) * (4 + pre[i+4]))
            i += 5
        else:
            out.append(c)
            i += 1
    return x, bytes(out)


def make(dest):
    names = []
    print("case\tn\tp\tP^n(p)\tbytes\tcompressed_sha256")
    def save(name, last, p, end, stream, expected=None):
        path = dest / name
        names.append(name)
        path.with_suffix(".bz2").write_bytes(stream)
        if expected is not None:
            assert bz2.decompress(stream) == expected
            path.with_suffix(".raw").write_bytes(expected)
        print(name, len(last), p, end, len(expected) if expected else 0,
              hashlib.sha256(stream).hexdigest(), sep="\t")
    for name, (last, p) in [
        ("swap", (b"aba" + b"z" * 65534, 1)),
        ("ties", periodic(b"ab", 65536, 32768)),
        ("three", periodic(b"abc", 899999, 299999)),
        ("count", periodic(b"qqqq\x08AB", 65539)),
        ("clipped", periodic(b"AAAA\x00B", 65538)),
        ("missing", periodic(b"AAAA\x00B", 65536)),
    ]:
        end, out = reference(last, p)
        if name == "missing":
            assert out is None
            save(name, last, p, end, pack(last, p, 0))
            continue
        assert out
        h = crc(out)
        save(name, last, p, end, pack(last, p, h), out)
        if name == "swap":
            assert out == b"ab" * 32768 + b"a" and end != p
            save("block-crc", last, p, end, pack(last, p, h ^ 1))
            save("combined-crc", last, p, end, pack(last, p, h, h ^ 1))
            save("bad-ptr", last, len(last), "-", pack(last, len(last), h))
    (dest / "list").write_text("".join(n + "\n" for n in names))


if __name__ == "__main__":
    make(Path(sys.argv[1]))
