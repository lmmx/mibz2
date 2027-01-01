"""Nominal sizes for an explicitly capped, discarded design. No decoder allocation claim."""

import sys
from pathlib import Path

from price import geometry, save
from record import WIKI

N = 900000
LIMIT = 1 << 16
WORDS = (1 << 13) - 257
NAMES = 1 << 13


def envelope(n, m, u):
    """Bound additional payloads on one worker and in one outstanding job."""
    # Reserve permanent tables for a full 20-bit mask and 13-bit name space.
    # Permit the old path when a cap is reached, before publishing a result.
    assert 0 < m <= n <= N and 0 <= u < LIMIT
    scratch = dict(
        masked_table=4 * (1 << 20),
        strip_locator=2 * n,
        strips=16 * (u + 1),
        image_bits=(n + 7) // 8,
        pair_names=2 * 256 * WORDS,
        word_index=16 * (2 * NAMES),
        # Optional full raw block if length settlement needs byte inspection.
        raw=n,
        controls=65536,
    )
    hold = dict(
        prefix=n - m,
        tag_directory=16 * NAMES,
        tags=2 * m,
        raw_letters=m,
        presence=(m + 7) // 8,
        quantum_descriptors=16 * ((m + 31) // 32 + 96),
    )
    return sum(scratch.values()), sum(hold.values())


def compute(out):
    """Tabulate nominal and active memory at the measured counts and format caps."""
    rows = []
    for name in WIKI:
        g = geometry(name)
        pairs = [envelope(x["n"], x["m"], x["strips"]) for x in g.values()]
        scratch = max(a for a, b in pairs)
        hold = max(b for a, b in pairs)
        print(f"{name} per-worker envelope {scratch}, per-job envelope {hold}")
        for width in (4, 8):
            # Ideal alignment proxy for a slot table. Count each block independently.
            n = sum(x["n"] for x in g.values())
            m = sum(x["m"] for x in g.values())
            lines = sum(x["lines" + str(width)] for x in g.values())
            pages = sum(x["pages" + str(width)] for x in g.values())
            union = sum(x["union" + str(width)] for x in g.values())
            upages = sum(x["upages" + str(width)] for x in g.values())
            w = max(g.values(), key=lambda x: x["n"] * width - x["m"] * 4)
            rows.append(
                dict(
                    corpus=name,
                    width=width,
                    raw_slots_bytes=width * n,
                    compact_4bytes=4 * m,
                    active_lines=lines,
                    active_line_bytes=lines * 64,
                    active_pages=pages,
                    union_lines=union,
                    union_line_bytes=union * 64,
                    union_pages=upages,
                    max_slot_delta=width * w["n"] - 4 * w["m"],
                    max_slot_delta_place=w["place"],
                    max_active_line_bytes=64 * max(x["lines" + str(width)] for x in g.values()),
                    max_active_page_bytes=4096 * max(x["pages" + str(width)] for x in g.values()),
                )
            )
    save(out / "footprint.tsv", rows)
    a, b = envelope(N, N, LIMIT - 1)
    print("Worst-case format envelope, scratch worker", a, "published job", b)
    for w in (4, 10):
        print(
            w,
            "workers",
            a * w + 5 * w * b,
            "bytes",
            f"{(a * w + 5 * w * b) / (1 << 20):.3f} MiB, plus existing buffers",
        )
    print(
        "4n vs 8n, nominal bytes per worker at 900k rows",
        4 * N,
        8 * N,
        "masked",
        4 * (1 << 20),
        8 * (1 << 20),
    )


if __name__ == "__main__":
    compute(Path(sys.argv[1]))
