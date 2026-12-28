"""Generate deterministic mixed orders, slow cases and matched controls."""
import bz2
import hashlib
import pathlib
import random
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
V5 = HERE.parent / "fused/results/review/memory"
sys.dont_write_bytecode = True
sys.path.insert(0, str(V5))
from bz import EMPTY, blocks, claim, pad, stream


def single(data, level, selectors=None, padding=0):
    (block,), _, _ = blocks(bz2.compress(data, level))
    if selectors:
        block = claim(block, selectors)
    return stream([pad(block, padding) if padding else block], level)


def cases():
    rng = random.Random(0x6CFE)
    witness = (V5 / "plus-7.25-one-worker.bz2").read_bytes()
    yield "witness", witness
    prefix = witness[:witness.index(EMPTY())]
    small = bytes(range(65, 75)) * 3
    wide = bz2.compress(bytes(range(256)), 9)
    narrow = bz2.compress(small, 9)
    yield "handoff", wide + prefix + EMPTY() * 8300
    yield "turns-near", (wide + narrow) * 60
    gap = EMPTY() * 600
    yield "turns-far", (wide + gap + narrow + gap) * 60
    yield "pads-exact", single(small, 9, padding=100_000) * 40
    yield "pads-excess", single(small, 9, 200, 100_000) * 40
    yield "empty", EMPTY()
    levels = list(range(1, 10))
    library = [prefix + EMPTY() * 8300, wide, narrow]
    for level in levels:
        short = single(small, level, 330 * level, 16_500)
        # Enough real literals for admission, too many for the early screen.
        raw = bytes(rng.randrange(190) for _ in range(20_000 * level))
        refused = single(raw, level)
        yield f"down-{level}", library[0] + short + refused
        yield f"up-{level}", refused + short + library[0]
        yield f"plain-{level}", bz2.compress(raw, level)
        library.extend([short, refused, bz2.compress(raw[:8000] * level, level)])
    for i in range(256):
        order = rng.choices(library, k=rng.randint(2, 10))
        if i % 3 == 0:
            order.insert(0, library[0])
        data = b"".join(order)
        yield f"order-{i:03}", data
        if i % 2 == 0:
            at = rng.randrange(len(data))
            yield f"bad-{i:03}", data[:at] + bytes([data[at] ^ 1]) + data[at + 1:]
    # Rebuild the V5 review's ex8/ex11 schedules from the saved prefix.
    (block,), _, _ = blocks(prefix)
    r = random.Random(4)
    for workers, count, copies, pairs in [(2, 2, 8, 3000000), (4, 4, 40, 4000000), (10, 8, 80, 3000000)]:
        first = stream([pad(block, pairs)], 9) + EMPTY() * 8100
        tails = []
        for _ in range(3):
            raw = bytes(r.randrange(250) for _ in range(7000)) + b'\1' * 300
            raw += bytes(r.randrange(200) for _ in range(500)) * 2
            (b,), _, _ = blocks(bz2.compress(raw, 3))
            b = claim(b, 1000)
            if len(b) < 65600:
                b = pad(b, (65700 - len(b)) // 4 + 1)
            tails.append(stream([b], 3))
        yield f"multi-{workers}", first * count + b"".join(tails[i % 3] for i in range(copies))


if __name__ == "__main__":
    dest = pathlib.Path(sys.argv[1])
    dest.mkdir(parents=True, exist_ok=True)
    for name, data in cases():
        if not name.startswith("bad-"):
            subprocess.run(["bzip2", "-t"], input=data, check=True)
        path = dest / (name + ".bz2")
        path.write_bytes(data)
        print(hashlib.sha256(data).hexdigest(), path.name, flush=True)
