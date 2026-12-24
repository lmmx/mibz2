"""Aggregate either rank-transport checker on all 116 held-out column dumps.

python3 transport_corpus.py ./rank_transport column_dump_directory --depth 8
python3 transport_corpus.py ./run_pairs column_dump_directory
"""

import argparse
from collections import defaultdict
from pathlib import Path
import subprocess


def run(program, directory, depth, retained_ranks):
    totals = defaultdict(list)
    peaks = defaultdict(int)
    nrows = 0
    for block in range(116):
        prefix = directory / str(block)
        nrows += prefix.with_suffix(".L").stat().st_size
        args = [
            str(program.resolve()),
            str(prefix.with_suffix(".L")),
            prefix.with_suffix(".primary").read_text().strip(),
            str(prefix.with_suffix(".skip")),
        ]
        if depth is not None:
            args.append(str(depth))
        elif retained_ranks:
            args.append("--retained-ranks")
        result = subprocess.run(args, check=True, capture_output=True, text=True)
        lines = result.stdout.splitlines()
        header = lines[0].split()
        assert len(lines) == 1 + (depth if depth is not None else 6)
        for line in lines[1:]:
            key, *counts = map(int, line.split())
            if not totals[key]:
                totals[key] = [0] * len(counts)
            totals[key] = [a + b for a, b in zip(totals[key], counts, strict=True)]
            peaks[key] = max(peaks[key], counts[header.index("records") - 1])
    assert nrows == 104398845
    print(*header, "peak_records_per_block")
    for key, counts in sorted(totals.items()):
        print(key, *counts, peaks[key])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("program", type=Path)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--depth", type=int)
    parser.add_argument("--retained-ranks", action="store_true")
    args = parser.parse_args()
    if args.retained_ranks and args.depth is not None:
        parser.error("--retained-ranks applies to the two-byte run join")
    run(args.program, args.directory, args.depth, args.retained_ranks)
