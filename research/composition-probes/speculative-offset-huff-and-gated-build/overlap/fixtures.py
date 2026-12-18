"""Tiny, independent bzip2 writers for the special-symbol and error checks."""

import bz2


def unsigned(value: int, width: int) -> str:
    assert 0 <= value < 1 << width
    return f"{value:0{width}b}"


def pack(bits: str) -> bytes:
    bits += "0" * (-len(bits) % 8)
    return int(bits, 2).to_bytes(len(bits) // 8, "big")


def crc32(data: bytes) -> int:
    crc = 0xFFFFFFFF
    for b in data:
        crc ^= b << 24
        for _ in range(8):
            crc = ((crc << 1) & 0xFFFFFFFF) ^ (0x04C11DB7 if crc >> 31 else 0)
    return crc ^ 0xFFFFFFFF


def canonical(lens: list[int]) -> list[str]:
    out = [""] * len(lens)
    code = 0
    for width in range(1, 21):
        code *= 2
        for i, n in enumerate(lens):
            if n == width:
                out[i] = unsigned(code, width)
                code += 1
    return out


def lengths(lens: list[int]) -> str:
    n = lens[0]
    s = unsigned(n, 5)
    for want in lens:
        s += ("10" if n < want else "11") * abs(want - n) + "0"
        n = want
    return s


def spelled(symbols: list[int], origin: int) -> bytes:
    # Invert the move-to-front stream, BWT and RLE1 independently.
    order = list(range(256))
    last = []
    scale = 1
    for s in symbols:
        if s < 2:
            last += [order[0]] * (scale * (s + 1))
            scale *= 2
        else:
            scale = 1
            order.insert(0, order.pop(s - 1))
            last.append(order[0])
    links = sorted(range(len(last)), key=last.__getitem__)
    out = bytearray()
    repeated = 0
    prev = -1
    p = origin
    for _ in range(len(last)):
        p = links[p]
        b = last[p]
        if repeated == 4:
            out.extend([prev] * b)
            repeated = 0
            prev = -1
        else:
            repeated = repeated + 1 if b == prev else 1
            out.append(b)
            prev = b
    assert repeated != 4
    return bytes(out)


def prefix(crc=0, origin=0) -> str:
    return unsigned(0x425A6839, 32) + unsigned(0x314159265359, 48) + unsigned(crc, 32) + "0" + unsigned(origin, 24)


def tables(lens: list[int], crc=0, origin=0, selectors=1024) -> str:
    # Two identical tables, 256 used bytes, all selectors choose table 0.
    return prefix(crc, origin) + "1" * 272 + "010" + unsigned(selectors, 15) + "0" * selectors + lengths(lens) * 2


def synthetic(long_256: bool) -> tuple[bytes, bytes, int]:
    lens = [1, 3, 4, 5, 6, 7, 8] + [10] * 248 + [20, 9, 11]
    if long_256:
        lens[255:] = [10, 20, 9]
    code = canonical(lens)
    symbols = [2, 3, 256, 1, 7, 5, 6, 0, 0, 2, 256, 255, 2, 1, 4, 2, 3, 1, 3] * 173
    raw = spelled(symbols, 17)
    crc = crc32(raw)
    start = tables(lens, crc, 17)
    body = "".join(code[s] for s in symbols + [257])
    wire = pack(start + body + unsigned(0x177245385090, 48) + unsigned(crc, 32))
    assert bz2.decompress(wire) == raw
    return wire, raw, len(start)


def malformed() -> dict[str, bytes]:
    wire, _, payload = synthetic(False)

    def flip(bit: int) -> bytes:
        out = bytearray(wire)
        out[bit // 8] ^= 128 >> (bit % 8)
        return bytes(out)

    full = prefix() + "1" * 272
    groups = full + "010"
    selector = groups + unsigned(1024, 15)
    after = selector + "0" * 1024
    # Sufficient zero padding distinguishes a header error from truncation.
    def bad(s: str) -> bytes:
        return pack(s + "0" * 512)

    less = [3] * 258
    codes = canonical([2, 3, 3] + [10] * 255)
    out = {
        "empty": b"",
        "not_bz": b"BZh0hello",
        "bad_magic": flip(35),
        "randomised": flip(112),
        "bad_origin": bad(prefix(origin=0xFFFFFF)),
        "no_symbols": bad(prefix()),
        "bad_groups": bad(full + "001"),
        "no_selectors": bad(groups),
        "bad_selector": bad(selector + "11"),
        "zero_length": bad(after),
        "length_21": bad(after + unsigned(21, 5)),
        "oversubscribed": bad(tables(less, selectors=1) + "010" * 64),
        "bad_code": bad(tables([4] + [20] * 257) + "1" * 64),
        "selector_overrun": bad(tables([2, 3, 3] + [10] * 255) + codes[2] * 51201),
        "header_cut": wire[:19],
        "payload_cut": wire[: payload // 8 + 17],
        "eof_cut": wire[:-1],
        "block_crc": flip(81),
        "stream_crc": flip(len(wire) * 8 - 10),
        "trailing": wire + b"junk",
        "second_bad_stream": wire + flip(81),
    }
    for i in range(48):
        out[f"symbol_mutation_{i}"] = flip(payload + i * 233)
    return out


if __name__ == "__main__":
    for flag in (False, True):
        enc, dec, pos = synthetic(flag)
        print(flag, len(enc), len(dec), pos)
    print(len(malformed()), "bad stream cases")
