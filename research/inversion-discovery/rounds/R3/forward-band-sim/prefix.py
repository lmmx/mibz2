"""Forward interval tower (counting only): bands of one non-literal segment share their path prefix until they split.
A forward interval simulation processes each distinct (segment, super-step prefix) once.  Counts distinct super-step
prefixes (trie nodes) vs the serial per-band super-steps, and the number of splits (trie nodes with > 1 child).
usage: python3 prefix.py ID ..."""
import json, sys
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R3/forward-band-sim")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
import fsim
for a in sys.argv[1:]:
    b = B.load(int(a)); T = fsim.piece_table(b); S = fsim.simulate(b, T)
    pidx = T["pidx"]; rigid_f = T["lastp"] == T["first"]; pfrag = T["pfrag"]
    src, dst, bos = S["step_src"], S["step_dst"], S["band_of_step"]
    rig = rigid_f[pfrag[src]].tolist(); dst_l = dst.tolist(); bos_l = bos.tolist()
    nb = len(S["bands"])
    R = T["R"]; rowsR = np.flatnonzero(R)
    prevR = np.concatenate(([False], R[:-1]))
    segs = np.flatnonzero(R & (~prevR | np.concatenate(([True], pidx[1:] != pidx[:-1]))))
    brow = rowsR[np.array([bd[0] for bd in S["bands"]])]
    sid = (np.searchsorted(segs, brow, side="right") - 1).tolist()
    # super-step key sequence per band: landing pieces after branching transitions (+ final R piece)
    keys = [[] for _ in range(nb)]
    for k in range(len(dst_l)):
        endb = (k + 1 == len(dst_l)) or (bos_l[k + 1] != bos_l[k])
        if (not rig[k]) or endb:
            keys[bos_l[k]].append(dst_l[k])
    serial = sum(len(x) for x in keys)
    trie = {}; nodes = 0; children = {}
    for bi in range(nb):
        node = ("seg", sid[bi])
        for kk in keys[bi]:
            nxt = (node, kk)
            if nxt not in trie:
                trie[nxt] = True; nodes += 1; children[node] = children.get(node, 0) + 1
            node = nxt
    splits = sum(1 for v in children.values() if v > 1)
    extra_children = sum(v - 1 for v in children.values() if v > 1)
    print(json.dumps(dict(block=int(a), serial_super_steps=serial, tower_super_events=nodes, saving_pct=round(100 * (1 - nodes / serial), 2),
                          split_nodes=splits, extra_children=extra_children)), flush=True)
