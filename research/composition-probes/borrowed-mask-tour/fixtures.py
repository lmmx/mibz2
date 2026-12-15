"""Same fixture generator as sentinel-tour-paid, plus transfer boundaries."""

import bz2
import random


def suite(train):
    r = random.Random(112122)
    valid = []
    for raw in [
        b"",
        b"Q",
        b"Q" * 800000,
        b"abc" * 400000,
        bytes(range(256)) * 678,
        r.randbytes(170111),
        ((b"a" * 7 + b"Z" * 5 + b"z" * 151) * 2600),
        (b"aabaaab" * 112000),
    ]:
        valid.append(bz2.compress(raw, compresslevel=1))
    text = b"".join(
        b'{"id":"Q%d","value":%d,"padding":%s}\n'
        % (n, r.randrange(10**7), b"x" * (n % 16))
        for n in range(16000)
    )
    valid.extend([bz2.compress(text), bz2.compress(text, 1), bz2.compress(text + text)])
    data = train.read_bytes()
    valid.append(data)
    broken = [x[:i] for x in valid[:-1] for i in (2, 13, len(x) // 2, len(x) - 1)]
    for buf in [valid[-4], data]:
        for i in sorted(
            {
                0,
                8,
                80,
                94,
                110,
                113,
                128,
                192,
                400,
                777,
                1012,
                *[r.randrange(128, 12000) for _ in range(40)],
            }
        ):
            # One bit, with low maximum length enforced by the real scanner.
            damaged = bytearray(buf[:900000])
            damaged[i // 8] ^= 1 << (7 - i % 8)
            broken.append(bytes(damaged))
    r = random.Random(3847)
    for length in [15, 16, 17, 31, 32, 33, 254, 255, 256, 1023]:
        raw = b"".join(
            r.randbytes(4) + bytes(range(65, 65 + length % 50)) + b"0" * (length // 2)
            for _ in range(2000)
        )
        valid.append(bz2.compress(raw))
    return valid, broken
