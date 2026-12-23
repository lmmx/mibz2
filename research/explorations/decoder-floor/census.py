"""Count disjoint rejection witnesses. No inversion, output or timing."""

import hashlib
import json
from pathlib import Path
import sys

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "two-cursor-same-table-scan"))
import two_cursor_sim as scan  # noqa: E402


def census(data):
    br = scan.Bits(data)
    cells = {w: np.zeros((4 * br.n + w - 1) // w, bool) for w in (8, 64, 512)}
    streams = blocks = symbols = payload = packed = byte_pack = 0

    def mark(left, right):
        # Inclusive bit intervals. A cell containing a whole edit is mandatory.
        for copy in range(4):
            offset = br.n * copy
            for w, seen in cells.items():
                a = (left + offset) // w
                b = (right + offset) // w
                seen[a[a == b]] = True

    while br.p < br.n:
        assert br.get(32) == 0x425A6839
        streams += 1
        while True:
            # 48-bit marker and 32-bit block or stream CRC, singleton edits.
            points = np.arange(br.p, br.p + 80)
            mark(points, points)
            magic = br.get(48)
            if magic == scan.END_MAGIC:
                br.get(32)
                br.p = (br.p + 7) // 8 * 8
                break
            assert magic == scan.BLOCK_MAGIC
            eob, tables, lens, selectors = scan.parse_block(br)
            assert all(max(row) <= 20 and min(row) >= 1 for row in lens)
            assert all(sum(1 << (20 - n) for n in row) <= 1 << 20 for row in lens)
            end = min(br.n, br.p + 20 * 50 * len(selectors))
            peek = scan.peek_array(br.bits, br.p, end)
            # As in scan.analyse_block, retain just the true code boundaries.
            starts, ends = [], []
            pos = 0
            while True:
                t = selectors[len(starts) // 50]
                length, symbol = tables[t]
                key = peek[pos]
                assert length[key] > 0
                start = br.p + pos
                pos += int(length[key])
                if symbol[key] == eob:
                    break
                starts.append(start)
                ends.append(start + lens[t][eob])  # EOB plus first magic bit
            br.p += pos
            payload += pos
            symbols += len(starts)
            blocks += 1
            last = -1
            byte_last = (starts[0] - 1) // 8 if starts else -1
            for a, b in zip(starts, ends):
                if a // 8 > byte_last and b // 8 < br.p // 8:
                    byte_pack += 1
                    byte_last = b // 8
                if a > last and b < br.p:
                    packed += 1
                    last = b
            left, right = np.array(starts, dtype=int), np.array(ends, dtype=int)
            mark(left[right < br.p], right[right < br.p])

    assert (streams, blocks, symbols) == (12, 431, 24978868)
    return {
        "payload_bits": 4 * payload,
        "disjoint_payload_edits": 4 * packed,
        "disjoint_payload_byte_edits": 4 * byte_pack,
        "singleton_marker_crc": 4 * (blocks + streams) * 80,
        "mandatory_cells": {str(w): int(seen.sum()) for w, seen in cells.items()},
    }


if __name__ == "__main__":
    raw = Path(sys.argv[1]).read_bytes()
    spec = json.loads((HERE.parents[2] / "bench/wikidata.json").read_text())
    assert hashlib.sha256(raw).hexdigest() == spec["corpus_sha256"]
    print(json.dumps(census(raw), indent=2))
