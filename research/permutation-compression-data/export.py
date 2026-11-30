"""Export raw little-endian u32 permutation vectors and a digest manifest."""
import argparse
import hashlib
import json
import random
import struct
from pathlib import Path


def lf(data):
    # Prefix-doubling suffix array on bytes + 1 and a unique smallest sentinel.
    # In suffix-array order LF takes a suffix start to the preceding text offset.
    ranks = [b + 1 for b in data] + [0]
    n = len(ranks)
    order = list(range(n))
    span = 1
    while span < n:
        def key(i):
            return ranks[i], ranks[i + span] if i + span < n else -1
        order.sort(key=key)
        new = [0] * n
        for a, b in zip(order, order[1:]):
            new[b] = new[a] + (key(a) != key(b))
        ranks = new
        if ranks[order[-1]] == n - 1:
            break
        span *= 2
    return [ranks[(p - 1) % n] for p in order]


def save(output, manifest, name, rows, source, **metadata):
    data = struct.pack(f'<{len(rows)}I', *rows)
    (output / f'{name}.u32le').write_bytes(data)
    manifest[name] = dict(n=len(rows), source=source,
                          sha256=hashlib.sha256(data).hexdigest(), **metadata)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    manifest = {}
    n = 65536
    for split, seeds in [('dev', [11, 19]), ('held', [31, 53])]:
        for seed in seeds:
            blocks = list(range(n // 64))
            random.Random(seed).shuffle(blocks)
            rows = [64 * b + j for b in blocks for j in range(64)]
            def emit(family):
                save(args.output, manifest, f'{split}-{seed}-{family}', rows,
                     'synthetic-v1', seed=seed, family=family)
            emit('block')
            rows[-1], rows[-2] = rows[-2], rows[-1]
            emit('defect')
            rows = list(range(n))
            random.Random(seed).shuffle(rows)
            emit('random')
    root = Path(__file__).resolve().parents[2]
    for split, name in [('dev', '2026-11-18-cutting-the-loop-open'),
                        ('held', '2026-11-25-the-decoder-as-a-queueing-network')]:
        path = Path('docs/site/blog') / (name + '.md')
        data = (root / path).read_bytes()[:n-1]
        assert len(data) == n - 1
        save(args.output, manifest, f'{split}-prose', lf(data), str(path),
             bytes_sha256=hashlib.sha256(data).hexdigest())
    (args.output / 'manifest.json').write_text(json.dumps(manifest, indent=2) + '\n')


if __name__ == '__main__':
    main()
