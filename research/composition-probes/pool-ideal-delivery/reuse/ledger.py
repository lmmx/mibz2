"""Price the registered size hint on each delivery lag before implementing the policy."""

from __future__ import annotations

import csv
import hashlib
import json
import sys
from pathlib import Path

LEDGER = Path(__file__).resolve().parents[2] / "pool-output-writeback-bounds/blocks_x4.tsv"
LEDGER_SHA = "683ced45ff891f178463cfc46077303416e90c311cb93786c8fed341307fc608"
X4_SHA = "0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e"
BLOCK_MAGIC = 0x314159265359
SMALL = 4096
FULL = 800 * 1024
WINDOW = 36


def magics(data: bytes) -> list[int]:
    """Every 48-bit block marker, including those not on byte boundaries."""
    indices = []
    length = len(data) * 8
    data += b"\x00"
    for off in range(8):
        # A marker at this bit offset always occupies the middle five bytes
        # of the seven containing bytes. Find them then check all 48 bits.
        inner = (BLOCK_MAGIC << (8 - off)).to_bytes(7, "big")[1:6]
        at = 0
        while (at := data.find(inner, at + 1)) != -1:
            start = (at - 1) * 8 + off
            if start + 48 > length:
                continue
            word = int.from_bytes(data[at - 1 : at + 6], "big")
            if (word >> (8 - off)) & ((1 << 48) - 1) == BLOCK_MAGIC:
                indices.append(start)
    return sorted(indices)


def account(sizes: list[int], lag: int, hints: list[bool] | None) -> dict[str, int]:
    """Count potential full-block fills and extra allocations for a fixed lag."""
    free: list[int] = []
    fills = misses = kept = 0
    for i, size in enumerate(sizes):
        if i >= lag and len(free) < WINDOW:
            free.append(sizes[i - lag])
        chosen = None
        if hints is not None:
            for j in reversed(range(len(free))):
                if (free[j] <= SMALL) == hints[i]:
                    chosen = free.pop(j)
                    break
        if chosen is None and len(free) > (0 if hints is None else 1):
            chosen = free.pop()
        if chosen is None:
            misses += 1
        if size >= FULL and (chosen is None or chosen <= SMALL):
            fills += FULL
        kept = max(len(free), kept)
    return {"potential_fill": fills, "allocations": misses, "max_spares": kept}


def measure(path: Path) -> dict:
    """Audit the source identities, evaluate every lag and apply the registration."""
    data = path.read_bytes() * 4
    if hashlib.sha256(data).hexdigest() != X4_SHA:
        raise ValueError("wrong x4 corpus")
    if hashlib.sha256(LEDGER.read_bytes()).hexdigest() != LEDGER_SHA:
        raise ValueError("wrong output ledger")
    with LEDGER.open() as src:
        cases = list(csv.DictReader(src, delimiter="\t"))
    if [int(row["block"]) for row in cases] != list(range(1724)):
        raise ValueError("unexpected ledger order")
    sizes = [int(row["decoded"]) for row in cases]
    if sum(sizes) != 838_800_784 or any(SMALL < s < FULL for s in sizes):
        raise ValueError("unexpected size distribution")
    bits = magics(data)
    if len(bits) != len(sizes) or bits[0] != 32:
        raise ValueError("unexpected candidate count or start")
    spans = [right - left for left, right in zip(bits, bits[1:] + [len(data) * 8], strict=True)]
    oracle = [s <= SMALL for s in sizes]
    hints = [span <= 8 * SMALL for span in spans]
    scores = []
    hits = {"hint": 0, "oracle": 0}
    for lag in range(1, WINDOW + 1):
        stack = account(sizes, lag, None)
        row = {"lag": lag, "stack": stack}
        for name, groups in (("hint", hints), ("oracle", oracle)):
            values = account(sizes, lag, groups)
            if (stack["potential_fill"] - values["potential_fill"]) * 10 > sum(sizes):
                hits[name] += 1
            row[name] = values
        scores.append(row)
    return {
        "x4": X4_SHA,
        "ledger": LEDGER_SHA,
        "small": sum(oracle),
        "mistakes": sum(x != y for x, y in zip(hints, oracle, strict=True)),
        "lags_passing": hits,
        "continue": all(h * 2 > WINDOW for h in hits.values()),
        "rows": scores,
    }


if __name__ == "__main__":
    print(json.dumps(measure(Path(sys.argv[1])), indent=2))
