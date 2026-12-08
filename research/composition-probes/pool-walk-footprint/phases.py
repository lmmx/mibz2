#!/usr/bin/env python3
"""Per-phase cache-model costs from callgrind outputs (pool-walk-footprint).

usage: phases.py CG_FILE...   -> TSV on stdout, one row per (file, phase)

Inclusive cost of each named phase function, parsed directly from the callgrind file
(self cost lines under fn=, plus the inclusive cost carried on each calls= line).
Phases (all #[inline(never)]; the last three are the branch-only probe wrappers):
  decode  pooled::probe_decode       every post-Huffman stage of a block (incl. the walk)
  read    pooled::probe_read         Huffman reading
  fold    pooled::probe_fold         the consumer's fold of delivered bytes
  lanes   open::lanes::lane_phase    the four-lane walk proper (writes out in flush order)
  permute open::lanes::chunk_permute the post-walk in-place 4 KiB chunk permutation
  stitch  open::lanes::tail_stitch   the post-walk backward tail stitch
  gather  open::lanes::gather        (gather arm) one disjoint cycle-order copy replacing both
DRAM bytes = 64 * (LL read misses + LL write misses + dirty LL evictions).
Dirty evictions are charged to the access that evicted the line, not to its writer.
"""
import re, sys

PHASES = {
    'decode': 'mibz2::pooled::probe_decode',
    'read': 'mibz2::pooled::probe_read',
    'fold': 'mibz2::pooled::probe_fold',
    'lanes': 'mibz2::open::lanes::lane_phase',
    'permute': 'mibz2::open::lanes::chunk_permute',
    'stitch': 'mibz2::open::lanes::tail_stitch',
    'gather': 'mibz2::open::lanes::gather',
    'find_runs': 'mibz2::rle::find_runs',
    'crc': 'mibz2::crc::clmul_update',
}

def parse(path):
    names, events = {}, None
    incl = {}
    cur = None
    pending_call = None
    def name_of(tok):
        m = re.match(r'\((\d+)\)(?:\s+(.*))?', tok)
        if m:
            i, n = m.group(1), m.group(2)
            if n:
                names[i] = n
            return names[i]
        return tok
    with open(path) as f:
        for line in f:
            line = line.rstrip('\n')
            if line.startswith('events:'):
                events = line.split()[1:]
                continue
            if line.startswith('fn='):
                cur = name_of(line[3:]); pending_call = None
                continue
            if line.startswith('cfn='):
                callee = name_of(line[4:]); continue
            if line.startswith('calls='):
                pending_call = True; continue
            if not line or not (line[0].isdigit() or line[0] in '+-*'):
                continue
            parts = line.split()
            costs = [int(x) for x in parts[1:]]
            if cur is None:
                continue
            acc = incl.setdefault(cur, [0] * len(events))
            # recursion-free here: a call line's cost is the callee's inclusive cost
            if pending_call and callee == cur:
                pending_call = None; continue
            for i, c in enumerate(costs):
                acc[i] += c
            pending_call = None
    return events, incl

def main():
    print('arm\tphase\tIr\tDr\tDw\tD1mr\tD1mw\tDLmr\tDLmw\tDLdirty\tDRAM_MB')
    for path in sys.argv[1:]:
        arm = path.rsplit('.', 1)[-1]
        events, incl = parse(path)
        ix = {e: i for i, e in enumerate(events)}
        for ph, pat in PHASES.items():
            tot = [0] * len(events)
            for fn, c in incl.items():
                if fn.startswith(pat) or fn.startswith('<' + pat) or (pat in fn and ph in ('find_runs','crc')):
                    if ph in ('find_runs','crc') and not fn.split('::')[-1].startswith(pat.split('::')[-1]):
                        continue
                    tot = [a + b for a, b in zip(tot, c)]
            g = lambda e: tot[ix[e]] if e in ix else 0
            dirty = g('ILdmr') + g('DLdmr') + g('DLdmw')
            dram = 64 * (g('ILmr') + g('DLmr') + g('DLmw') + dirty) / 1e6
            print(f"{arm}\t{ph}\t{g('Ir')}\t{g('Dr')}\t{g('Dw')}\t{g('D1mr')}\t{g('D1mw')}\t{g('DLmr')}\t{g('DLmw')}\t{dirty}\t{dram:.1f}")

if __name__ == '__main__':
    main()
