"""Check the r=n residue and allow repeated labels on arbitrary small slopes."""
from pathlib import Path
import csv
import json
import struct
import subprocess
import sys
import tempfile

sys.path.insert(0, '../../explorations/ground-up-decoder')
import bz

base = Path('../../cost-map/results')
blocks = [r for r in csv.DictReader((base / 'all-corpora-blocks.tsv').open(), delimiter='\t')
          if r['corpus'] == 'wikidata']
hits = []
seen = checked = 0
with tempfile.TemporaryDirectory() as tmp:
    for i in range(12):
        data = subprocess.check_output(['git', 'show',
            f'21f17ee6f953542e4b5af5fb3642739f47c90245:windows/wikidata-20261019/w{i:02}.bin'])
        # Last magic in each window starts an incomplete block.
        for pos in bz.find_blocks(data)[:-1]:
            r = blocks[seen]
            seen += 1
            header = bz.Bits(data, pos + 48 + 32 + 1)
            assert header.get(24) == int(r['orig_ptr'])
            if r['mtf_runs'] != r['n']:
                continue
            checked += 1
            block = bz.decode_block(data, pos)
            col, p, used = block['L'], block['orig'], block['used']
            n, a, crc = len(col), len(used), block['crc']
            assert n == int(r['n']) and a == int(r['in_use_syms'])
            assert all(col[1:] != col[:-1])
            raw, psi = bz.inv_bwt(col, p)
            assert bz.crc32_bz(bz.rle1_expand(bytes(raw))) == crc
            hit = 2 <= a < n and any(
                all(a*x+b == n*used.index(int(col[y])) + y for x, y in enumerate(psi))
                for b in range(a))
            name = ('a' if hit else 'b') + r['block']
            if hit:
                hits.append((r['block'], n, a))
            tokens = block['tokens']
            (Path(tmp) / name).write_bytes(struct.pack('<IIII', a, p, n, crc) + bytes(used)
                                         + struct.pack(f'<{len(tokens)}H', *tokens))
    assert seen == 431 and checked == 48
    subprocess.run(['rustc', '--edition=2021', '-O', 'probe.rs', '-o', tmp+'/probe'], check=True)
    subprocess.run([tmp+'/probe', *sorted(Path(tmp).glob('[ab][0-9]*'))], check=True,
                   env={'CHECK_ONLY': '1'}, stdout=subprocess.DEVNULL)
print('headers', seen, 'checked', checked, 'hits (block,n,a)', hits)
p = json.loads((base / 'i9-prices.json').read_text())['atlas_primitives']
opened = [r for r in blocks if int(r['is_open_10t'])]
assert len(opened) == 233
for group in (opened[:117], opened[117:], opened):
    missed = sum(max(0, int(r['rows_gt16']) - 16*int(r['runs_gt16']) - 16*255) for r in group)
    print('blocks', len(group), 'link floor', missed, 'L2 ms',
          round(missed * p['rand_hop_mlp_open_l2']['ns_10t'] / 1e6, 3))
