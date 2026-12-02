"""Small real-source and synthetic logical-cost census; no elapsed-time benchmark."""
import hashlib
import json
import random
from pathlib import Path

from mtf_chunks import consume, partition, summarize


def cyclic_bwt(data):
    n = len(data)
    order = list(range(n))
    ranks = list(data)
    width = 1
    while width < n:
        order.sort(key=lambda i: (ranks[i], ranks[(i + width) % n]))
        updated = [0] * n
        group = 0
        previous = None
        for i in order:
            key = (ranks[i], ranks[(i + width) % n])
            if previous is not None and previous != key:
                group += 1
            updated[i] = group
            previous = key
        ranks = updated
        if group + 1 == n:
            break
        width *= 2
    return bytes(data[(i - 1) % n] for i in order)


def encode(last):
    alphabet = sorted(set(last))
    order = alphabet.copy()
    symbols = []
    zeros = 0

    def flush():
        nonlocal zeros
        while zeros:
            symbols.append((zeros - 1) & 1)
            zeros = (zeros - 1) >> 1

    for byte in last:
        rank = order.index(byte)
        if rank == 0:
            zeros += 1
        else:
            flush()
            symbols.append(rank + 1)
            order.pop(rank)
            order.insert(0, byte)
    flush()
    symbols.append(len(alphabet) + 1)
    return symbols, alphabet


def main():
    root = Path(__file__).resolve().parents[3]
    rng = random.Random(0x4D5446)
    fixtures = [
        ("src/lib.rs:first32768", (root / "src/lib.rs").read_bytes()[:32768]),
        ("src/rle.rs:first32768", (root / "src/rle.rs").read_bytes()[:32768]),
        ("synthetic:constant", b"A" * 32768),
        ("synthetic:uniform-seed-0x4d5446", bytes(rng.randrange(256) for _ in range(32768))),
    ]
    rows = []
    for name, data in fixtures:
        last = cyclic_bwt(data)
        symbols, alphabet = encode(last)
        q = len(alphabet)
        for target in (256, 1024, 4096):
            chunks = [summarize(p, q) for p in partition(symbols, q, target)]
            out, counts, error = consume(chunks, alphabet, len(data))
            assert error is None and out == last
            assert counts == tuple(last.count(i) for i in range(256))
            events = sum(len(c.events) for c in chunks)
            k = len(chunks)
            # Explicit hypothetical native layouts, not Python size or RSS.
            rows.append({
                "fixture": name, "input_sha256": hashlib.sha256(data).hexdigest(),
                "last_column_sha256": hashlib.sha256(last).hexdigest(),
                "output_bytes": len(last), "alphabet": q, "symbols": len(symbols),
                "target": target, "chunks": k, "events": events,
                "permutation_entries": k * q,
                "expanded_rank_scratch_bytes": len(last),
                "packed_event_scratch_bytes": events * 5,
                "aligned_event_scratch_bytes": events * 8,
                "permutation_plus_prefix_bytes": 2 * k * q,
                "exact": True,
            })
    print(json.dumps(rows, indent=2))


if __name__ == "__main__":
    main()
