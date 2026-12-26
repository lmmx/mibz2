"""Independent re-implementation (reconcile check) of the checkpoint's run-graph and chain claims
(s3.1 both1 counts, s3.3 chain anatomy, s4 bench counts) and of the trie / Patricia counts.
Own code: vectorised boundary-union refinement instead of the two-pointer merge; own psi walk;
own dict-trie for the Patricia count. Reads TRAIN blocks only."""
import sys, json, pathlib
import numpy as np
DATA = pathlib.Path(sys.argv[1]); ids = [int(x) for x in sys.argv[2].split(",")]; trie_ids = set(int(x) for x in sys.argv[3].split(",")) if len(sys.argv) > 3 else set()
man = {}
rows = (DATA / "x1" / "manifest.tsv").read_text().splitlines(); head = rows[0].split("\t")
for r_ in rows[1:]:
    d = dict(zip(head, map(int, r_.split("\t")))); man[d["ord"]] = d
SEP = 44
agg = dict(r=0, both1_nk=0, both1_ns=0, heads=0, hops=0, n_ref=0)
lens_all = []; dist_all = []; w_all = []
out = []
for o in ids:
    assert o < 117
    L = np.fromfile(DATA / "x1" / f"b{o:04d}.L", dtype=np.uint8); n = len(L); p = man[o]["primary"]
    chg = np.flatnonzero(L[1:] != L[:-1]) + 1
    st = np.concatenate(([0], chg)); en = np.concatenate((chg, [n])); ln = en - st; by = L[st]; r = len(st)
    order = np.lexsort((st, by))                    # runs in F order: by byte, then row
    fen = np.cumsum(ln[order])                      # F-interval ends (LF images laid out in row space)
    bnd = np.union1d(en, fen)                       # refined interval ends
    a = np.concatenate(([0], bnd[:-1]))
    li = np.searchsorted(en, a, side="right"); fi = np.searchsorted(fen, a, side="right")
    out_deg = np.bincount(li, minlength=r); in_deg = np.bincount(order[fi], minlength=r)
    nxt = np.full(r, -1, np.int64); m1 = out_deg[li] == 1; nxt[li[m1]] = order[fi[m1]]
    kp = int(np.searchsorted(st, p, side="right") - 1)
    b1 = (in_deg == 1) & (out_deg == 1) & (by != SEP)
    b1_ns = b1.copy(); b1_ns[kp] = False
    # chains over b1 (bench definition: no kp exclusion)
    tgt = nxt[b1]; haspred = np.zeros(r, bool); haspred[tgt[tgt >= 0]] = True
    heads = np.flatnonzero(b1 & ~haspred)
    clen = []; seen = 0
    nl = nxt.tolist(); bl = b1.tolist()
    for h in heads.tolist():
        k = h; c = 0
        while bl[k]:
            c += 1; k = nl[k]
        clen.append(c); seen += c
    ks = np.flatnonzero(b1); dist = np.abs(nxt[ks] - ks)
    rec = dict(ord=o, r=r, n_ref=len(a), both1_nokp=int(b1.sum()), both1_nonsep=int(b1_ns.sum()), heads=len(heads), hops=seen,
               mean_len=round(seen / max(1, len(heads)), 3), p50=int(np.percentile(clen, 50)), p90=int(np.percentile(clen, 90)), max=int(max(clen)),
               jump_gt64=round(float(np.mean(dist > 64)), 4), jump_gt4096=round(float(np.mean(dist > 4096)), 4), med_jump_over_r=round(float(np.median(dist)) / r, 3),
               width_le16=round(float(np.mean(ln[ks] <= 16)), 4))
    if o in trie_ids:
        # own psi walk -> words -> dict trie
        cnt = np.bincount(L, minlength=256); C = np.concatenate(([0], np.cumsum(cnt)[:-1]))
        srt = np.argsort(L, kind="stable"); psi = srt  # psi[j] = L-row of F-row j (stable)
        F = L[srt]; X = (L == SEP); X[p] = True
        psil = psi.tolist(); Fl = F.tolist(); Xl = X.tolist()
        cur = p; buf = bytearray(); words = set(); steps = 0; lam = 0; V = 0
        while True:
            buf.append(Fl[cur]); cur = psil[cur]; steps += 1
            if Xl[cur]:
                V += 1; wb = bytes(buf); buf = bytearray()
                if wb not in words: words.add(wb); lam += len(wb)
                if cur == p: break
        trie = {}; nodes = 0
        for w in words:
            t = trie
            for ch in w:
                if ch not in t: t[ch] = {}; nodes += 1
                t = t[ch]
            t[-1] = {}  # end marker
        def pat(t, depth0=True):
            kids = [k for k in t if k != -1]; end = -1 in t
            c = 0
            if (len(kids) + end) >= 2 or (end and not kids): c = 1
            return c + sum(pat(t[k]) for k in kids)
        sys.setrecursionlimit(100000)
        rootkids = [k for k in trie if k != -1]
        npat = sum(pat(trie[k]) for k in rootkids)
        rec.update(steps=steps, single_cycle=(steps == n), V=V, D=len(words), Lambda=lam, n_trie=nodes, n_patricia=npat)
    out.append(rec); print(json.dumps(rec), flush=True)
    for k in ("r", "heads", "hops", "n_ref"): agg[k] += rec[k]
    agg["both1_nk"] += rec["both1_nokp"]; agg["both1_ns"] += rec["both1_nonsep"]
print("AGG", json.dumps(agg), "mean_chain_len", round(agg["hops"] / agg["heads"], 3), "heads/r", round(agg["heads"] / agg["r"], 4), "n_ref/r", round(agg["n_ref"] / agg["r"], 4))
