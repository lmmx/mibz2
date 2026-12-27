"""Small independent bzip2 fixture writer. Only equal-length canonical codes."""

import bz2
import ctypes as ct
from ctypes.util import find_library
import itertools
import subprocess
import sys


def psi(L):
    """Return the stable forward permutation."""
    return sorted(range(len(L)), key=L.__getitem__)


def walk(L, o):
    """Read exactly n steps, including partial repetitions."""
    p = psi(L)
    out = bytearray()
    for _ in L:
        o = p[o]
        out.append(L[o])
    return bytes(out)


def crc(s):
    """Compute the non-reflected bzip2 CRC directly by bits."""
    r = 0xFFFFFFFF
    for x in s:
        r ^= x << 24
        for _ in range(8):
            r = ((r << 1) & 0xFFFFFFFF) ^ (0x04C11DB7 if r >> 31 else 0)
    return r ^ 0xFFFFFFFF


def bits(x, n):
    """Represent a bounded unsigned field MSB first."""
    assert 0 <= x < 1 << n
    return f"{x:0{n}b}"


def pack(s):
    """Zero-pad to an octet boundary."""
    return int(s + "0" * (-len(s) % 8), 2).to_bytes((len(s) + 7) // 8, "big")


def block(L, o, plain, random=False, check=None, alphabet=None, selectors=None):
    """Emit a block from a chosen last column and checksum witness."""
    alphabet = alphabet or sorted(set(L))
    a = alphabet.copy()
    codes = []
    run = 0
    for x in [*L, None]:
        if x == a[0]:
            run += 1
            continue
        while run:
            run -= 1
            codes.append(run % 2)
            run //= 2
        if x is not None:
            j = a.index(x)
            codes.append(j + 1)
            a.insert(0, a.pop(j))
    codes.append(len(a) + 1)
    width = (len(a) + 1).bit_length()
    used = ["".join(str(int(i in a)) for i in range(k, k + 16)) for k in range(0, 256, 16)]
    flags = "".join(str(int("1" in s)) for s in used)
    mapping = flags + "".join(s for s in used if "1" in s)
    count = (len(codes) + 49) // 50 if selectors is None else selectors
    check = crc(plain) if check is None else check
    return (
        bits(0x314159265359, 48)
        + bits(check, 32)
        + bits(int(random), 1)
        + bits(o, 24)
        + mapping
        + bits(2, 3)
        + bits(count, 15)
        + "0" * count
        + (bits(width, 5) + "0" * (len(a) + 2)) * 2
        + "".join(bits(c, width) for c in codes)
    ), check


def stream(*blocks, footer=None):
    """Frame blocks and fold CRCs in order."""
    value = 0
    s = bits(0x425A6831, 32)
    for body, c in blocks:
        s += body
        value = ((value << 1) & 0xFFFFFFFF) ^ (value >> 31) ^ c
    return pack(s + bits(0x177245385090, 48) + bits(value if footer is None else footer, 32))


def nested():
    """Hide a CRC-valid inner block in outer codewords."""
    # A complete CRC-valid one-letter block lives *inside* outer Huffman data.
    inner = block(b"A", 0, b"A")[0]
    alphabet = list(range(254))
    for pad in range(8):
        body = "1" * pad + inner
        body += "0" * (-len(body) % 8)
        codes = list(pack(body))
        if 255 in codes:
            continue
        a = alphabet.copy()
        L = bytearray()
        weight = 1
        for code in codes:
            if code < 2:
                L.extend([a[0]] * ((code + 1) * weight))
                weight *= 2
            else:
                weight = 1
                a.insert(0, a.pop(code - 1))
                L.append(a[0])
        for o in range(len(L)):
            plain = walk(L, o)
            if any(len(list(g)) >= 4 for _, g in itertools.groupby(plain)):
                continue
            outer = block(L, o, plain, alphabet=alphabet)
            at = 32 + len(outer[0]) - 8 - len(body) + pad
            data = stream(outer)
            assert bits(int.from_bytes(data, "big"), 8 * len(data))[at : at + len(inner)] == inner
            return data, at, at + len(inner), plain
    raise AssertionError("no embedding")


def encoded(t):
    """Encode a short text with no RLE quartet."""
    rots = sorted(t[i:] + t[:i] for i in range(len(t)))
    return stream(block(bytes(r[-1] for r in rots), rots.index(t), t))


def grammar_cases():
    """Single-field and code-path differences around EOB."""
    # Here one 16-symbol mapping group is present. Relative to block magic:
    # 105 + 32 + 3 + 15 bits precede the selectors.
    at = 155
    one, c = block(b"A", 0, b"A")
    assert one[at:] == "0" + ("00010" + "000") * 2 + "0010"
    yield "empty-block", stream(block(b"", 0, b"", alphabet=[65]))
    yield "literal-256", stream(block(b"\xff", 0, b"\xff", alphabet=list(range(256))))
    # Same final length two, but intermediate lengths differ.
    p = at + 1 + 5
    yield "delta-loop", stream((one[:p] + "10" + "11" + one[p:], c))
    yield "delta-dip", stream((one[:p] + "11" * 2 + "10" * 2 + one[p:], c))
    # The second table is never selected but its initial length must be legal.
    p = at + 1 + 8
    yield "bad-unused", stream((one[:p] + "00000" + one[p + 5 :], c))
    extra, c = block(b"A", 0, b"A", selectors=18003)
    p = at + 18002
    yield "bad-surplus", stream((extra[:p] + "110" + extra[p + 1 :], c))
    # Fifty literal index-one moves, followed by EOB. Group 1 has width 3.
    L = b"BA" * 25
    assert walk(L, 0) == b"AAAAABAB" * 6 + b"AA"
    plain = (b"A" * 69 + b"BAB") * 6 + b"AA"
    yield "overrun-51", stream(block(L, 0, plain, selectors=1))
    body, c = block(L, 0, plain)
    assert body[at:] == "00" + ("00010" + "0000") * 2 + "10" * 50 + "11"
    switched = body[:at] + "010" + "00010" + "0000" + "00011" + "0000" + "10" * 50 + "011"
    yield "switch-51", stream((switched, c))


def fixtures():
    """Yield named streams, including deliberate errors."""
    A = block(b"A", 0, b"A")
    B = block(b"B", 0, b"B")
    yield "empty", stream()
    yield "single", stream(A)
    yield from grammar_cases()
    yield "extra-selectors", stream(block(b"A", 0, b"A", selectors=18003))
    yield "no-selectors", stream(block(b"A", 0, b"A", selectors=0))
    yield "unequal", stream(A, block(b"AAAAA", 2, b"A" * 69), B)
    yield "mark-17", stream(block(b"A" * 17, 8, b"A" * 209))
    yield "raw-flip", stream(block(b"BA", 0, b"AB"))
    yield "reverse", stream(block(b"BAA", 1, b"ABA"))
    yield "reverse-35", stream(block(b"B" * 17 + b"A" * 18, 0, b"A" + b"AB" * 17))
    yield "lifo", stream(block(b"ABA", 0, b"AAA"))
    yield "late-bad", stream(A, block(b"B", 0, b"B", check=0))
    yield "concat-bad", stream(A) + stream(block(b"B", 0, b"B", check=0))
    yield "two-bad", stream(block(b"A", 0, b"A", check=0), block(b"B", 0, b"B", check=0))
    yield "boundary-run", stream(block(b"AAA", 0, b"AAA"), A)
    odd = block(b"AB", 0, b"AA")
    assert len(odd[0]) % 8
    yield "padding", stream(odd)[:-1] + bytes([stream(odd)[-1] | 1])
    yield "periodic-tie", stream(block(b"AA", 1, b"AA"))
    yield "periodic", stream(block(b"BBAA", 1, b"ABAB"))
    yield "nonimage", stream(block(b"AB", 0, b"AA"))
    yield "miss", stream(block(b"AB", 1, b"BB"))
    yield "partial-cycle", stream(block(b"ABA", 1, b"ABA"))
    yield "four-eof", stream(block(b"AAAA", 0, b"AAAA"))
    yield "four-wrap", stream(block(b"AAAA", 0, b"A" * 69))
    for k in [0, 65, 255]:
        t = b"A" * 4 + bytes([k])
        rots = sorted(t[i:] + t[:i] for i in range(len(t)))
        yield (
            "count-" + str(k),
            stream(block(bytes(r[-1] for r in rots), rots.index(t), b"A" * (4 + k))),
        )
    yield "random-flag", stream(block(b"A", 0, b"A", True))
    yield "bad-orig", stream(block(b"A", 1, b"A"))
    yield "bad-block", stream(block(b"A", 0, b"A", check=crc(b"B")))
    yield "bad-footer", stream(A, footer=0)
    yield "two", stream(A, B)
    yield (
        "swapped-fold",
        stream(A, B, footer=(((crc(b"B") << 1) & 0xFFFFFFFF) ^ (crc(b"B") >> 31) ^ crc(b"A"))),
    )
    yield "concat", stream(A) + stream(B)
    yield "truncated", stream(A)[:-1]
    yield "junk", stream(A) + b"x"
    yield "nested", nested()[0]
    yield "crc-left", encoded(b"ABCDE")
    yield "crc-right", encoded(bytes(x ^ y for x, y in zip(b"ABCDE", bytes.fromhex("0104c11db7"))))


def rust(exe, mode, data):
    """Return bytes or the probe's exact error kind."""
    r = subprocess.run([exe, mode], input=data, capture_output=True, timeout=20)
    assert r.returncode in (0, 1), r.stderr
    return r.stdout if not r.returncode else r.stderr.decode().strip()


def lib(data):
    """Call the Python binding, retaining its wrapper policy."""
    try:
        return bz2.decompress(data)
    except (OSError, EOFError, ValueError) as e:
        return type(e).__name__


def first_stream(data):
    """Direct libbz2 one-stream API. The named cases fit in 1024 bytes."""
    fn = ct.CDLL(find_library("bz2") or "libbz2.so.1").BZ2_bzBuffToBuffDecompress
    fn.argtypes = [ct.c_void_p, ct.POINTER(ct.c_uint), ct.c_char_p, ct.c_uint, ct.c_int, ct.c_int]
    fn.restype = ct.c_int
    buf = ct.create_string_buffer(1024)
    size = ct.c_uint(len(buf))
    rc = fn(buf, ct.byref(size), data, len(data), 0, 0)
    assert rc in (0, -4, -5, -7), rc
    return f"BZ({rc})" if rc else buf.raw[: size.value]


def label(x):
    """Summarise bytes after full comparison."""
    if isinstance(x, bytes):
        return f"{len(x)}:{x[:8].hex()}:{crc(x):08x}"
    return x


if __name__ == "__main__":
    print("case\tsize\tpython-bz2\tlib-first\tserial\tparallel2\terror-block\terror-bit")
    for name, data in fixtures():
        outputs = [lib(data), first_stream(data)] + [
            rust(sys.argv[1], mode, data) for mode in ("serial", "parallel")
        ]
        oracle, first, serial, parallel = outputs
        location = ["-", "-"]
        if isinstance(serial, str):
            loc = subprocess.check_output([sys.argv[1], "recover"], input=data, timeout=15)
            block_index, bit, reason = loc.decode().strip().split(" ", 2)
            assert reason == serial
            location = [block_index, bit]
        print(name, len(data), *map(label, outputs), *location, sep="\t")
        if isinstance(oracle, bytes):
            assert first == (b"A" if name == "concat" else oracle), (name, outputs)
        else:
            assert isinstance(first, str), (name, outputs)
        for mode in ("plain", "segmented", "cells", "open"):
            assert rust(sys.argv[1], mode, data) == serial, (name, mode)
        assert serial == parallel, (name, outputs)
        if name in ("junk", "random-flag"):
            assert (
                oracle == b"A"
                and serial == {"junk": "TrailingData", "random-flag": "Randomised"}[name]
            )
        elif name == "concat-bad":
            # Python discards an invalid later stream after one success.
            assert first == oracle == b"A" and serial.startswith("BlockCrc")
            assert first_stream(data[len(stream(block(b"A", 0, b"A"))) :]) == "BZ(-4)"
            assert subprocess.run(["bzip2", "-dc"], input=data, capture_output=True).returncode == 2
        elif isinstance(oracle, bytes):
            assert serial == oracle, (name, outputs)
        else:
            assert isinstance(serial, str), (name, outputs)
    data, start, end, plain = nested()
    assert subprocess.check_output([sys.argv[1], "range", str(start), str(end)], input=data) == b"A"
    assert lib(data) == plain
    print(f"nested block [{start},{end}) -> A")
    rows = dict(fixtures())
    for name, cap, expected in [
        ("two", 1, "None [41]"),
        ("two", 2, "Some(2) [41, 42]"),
        ("bad-footer", 1, "None [41]"),
        ("unequal", 72, "Some(71) [" + ", ".join(["41"] * 70 + ["42", "cc"]) + "]"),
        ("nested", 72, "None"),
    ]:
        result = (
            subprocess.check_output([sys.argv[1], "place", str(cap)], input=rows[name], timeout=15)
            .decode()
            .strip()
        )
        assert result.startswith(expected), (name, result)
        print("place", name, cap, result[:28])
    for name, cap, retry in [
        ("two", 1, True),
        ("two", 2, False),
        ("nested", 72, True),
        ("unequal", 72, False),
    ]:
        res = subprocess.run(
            [sys.argv[1], "budget", str(cap)],
            input=rows[name],
            capture_output=True,
            check=True,
            timeout=15,
        )
        assert res.stdout == lib(rows[name])
        assert res.stderr.strip() == (b"retry=true" if retry else b"retry=false")
        print("budget", name, cap, res.stderr.decode().strip())
