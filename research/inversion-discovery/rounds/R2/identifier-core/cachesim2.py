"""identifier-core R2: two-phase contracted design (D2), cache model on the same machine as cachesim.py.

D2: K = p1AA_id (Pass-1 class). Phase 1 walks every K stretch (maximal run of consecutive K visits; entry x has a
non-K predecessor z) from its entry to its exit e (psiR(e) = y not in K) in a DENSE K table (K-rank, 4 B or 3 B),
writing the literal bytes into a stretch buffer, then patches z's slot in the dense non-K table (N-rank, 4 B) with
(stretch id, y). Phase 2 chases only non-K rows on the contracted links (y follows z directly).
Order: stretches in the order of D(z) (wiring discovers N->K links bucket by bucket, band by band; D order of z is
the stand-in); 12 lanes, next stretch to the first free lane, round-robin steps. Phase 2: Open's lane model on the
N-only tour (96 anchors at N-ranks root + i*mN//96).
Accesses: phase 1 one K-table load per K visit + one N-table store (patch) per stretch; phase 2 one N-table load per
N visit. Fully associative LRU 32 KiB / 256 KiB / 1 MiB, 64 B lines, cache state carried from phase 1 into phase 2.
usage: cachesim2.py IDS|s12|all [kbytes=4|3] [order=dz|ix|rand|tour] [rule=p1AA_id|rA_id]
"""
import sys, json, time
from collections import OrderedDict
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
import numpy as np

S12 = [47, 120, 194, 85, 5, 41, 359, 367, 305, 321, 399, 387]
arg = sys.argv[1]
ids = S12 if arg == "s12" else (B.ids() if arg == "all" else [int(x) for x in arg.split(",")])
KB = int(sys.argv[2]) if len(sys.argv) > 2 else 4
RULE = sys.argv[4] if len(sys.argv) > 4 else "p1AA_id"   # or rA_id (F-bucket class)
ORD = sys.argv[3] if len(sys.argv) > 3 else "ix"   # stretch order: ix = I order of entry x (wiring discovery), dz = D(z), rand, tour
A = np.zeros(256, bool)
for ch in b"0123456789abcdefABCDEF$-": A[ch] = True
CAPS = (512, 4096, 16384)

def interleave(seqs_len, nl=12):
    """given job lengths in job order, assign to lanes (first free lane) and return (job, offset) in global order"""
    lane_t = np.zeros(nl, np.int64)
    job_lane = np.empty(len(seqs_len), np.int64); job_t0 = np.empty(len(seqs_len), np.int64)
    for j, L_ in enumerate(seqs_len.tolist()):
        l = int(np.argmin(lane_t)); job_lane[j] = l; job_t0[j] = lane_t[l]; lane_t[l] += L_
    return job_lane, job_t0, int(lane_t.max())

def run(caches, lines):
    hits = np.zeros((len(caches), len(lines)), bool)
    ll = lines.tolist()
    for c, (od, cap) in enumerate(caches):
        h = hits[c]
        for i, x in enumerate(ll):
            if x in od:
                od.move_to_end(x); h[i] = True
            else:
                od[x] = None
                if len(od) > cap: od.popitem(last=False)
    return hits

def block(i):
    b = B.load(i); n, p = b.n, b.p
    st, ln, by = b.runs(); w = np.repeat(ln, ln)
    R = b.open_retained(); m = int(R.sum())
    cnt = np.bincount(b.L, minlength=256); F = np.repeat(np.arange(256, dtype=np.uint8), cnt)
    notp = np.ones(n, bool); notp[p] = False
    K = (R & (w <= 16) & A[F] & A[b.L] & notp) if RULE == "p1AA_id" else (R & A[F] & notp)
    N = R & ~K
    Kr = np.cumsum(K) - 1; Nr = np.cumsum(N) - 1; D = np.cumsum(R) - 1
    tr, tt, tl = b.tour(R)
    kv = K[tr]
    assert not kv[0]                                  # tour starts at p, which is never in K
    # stretches: maximal runs of kv (linear is cyclic here since kv[0] is False)
    d = np.diff(np.concatenate(([0], kv.astype(np.int8), [0])))
    s0 = np.flatnonzero(d == 1); s1 = np.flatnonzero(d == -1)
    slen = s1 - s0
    z = tr[s0 - 1]                                    # non-K predecessor row of each stretch
    if ORD == "dz": order = np.argsort(D[z], kind="stable")           # wiring order stand-in
    elif ORD == "rand": order = np.random.default_rng(i).permutation(len(z))
    elif ORD == "ix": order = np.lexsort((tr[s0], b.L[tr[s0]]))     # wiring discovery order: (L[x], x) = I order of the entry
    else: order = np.arange(len(z))                                    # tour order (oracle)
    s0o, sleno, zo = s0[order], slen[order], z[order]
    lane, t0, mk1 = interleave(sleno + 1)             # +1: the patch store at the end of each stretch
    # phase-1 events: for job j, offsets 0..len-1 are K loads, offset len is the patch store
    tot1 = int((sleno + 1).sum())
    ev_job = np.repeat(np.arange(len(sleno)), sleno + 1)
    ev_off = np.arange(tot1) - np.repeat(np.cumsum(sleno + 1) - (sleno + 1), sleno + 1)
    ev_k = t0[ev_job] + ev_off; ev_l = lane[ev_job]
    g1 = np.lexsort((ev_l, ev_k))
    ev_job, ev_off = ev_job[g1], ev_off[g1]
    is_patch = ev_off == sleno[ev_job]
    krow = tr[np.minimum(s0o[ev_job] + ev_off, m - 1)]
    kline = (Kr[krow] * KB) >> 6
    nline = (1 << 40) + (Nr[zo[ev_job]] >> 4)
    lines1 = np.where(is_patch, nline, kline)
    # phase 2: N-only tour with Open's lane model
    nv = ~kv
    ntr = tr[nv]; mN = len(ntr)
    nd = Nr[ntr]
    root = int(Nr[p]); anchors = (root + np.arange(96) * (mN // 96)) % mN
    tpos = np.empty(mN, np.int64); tpos[nd] = np.arange(mN)
    seg = tpos[anchors]; o = np.argsort(seg, kind="stable")
    seg_len = np.empty(96, np.int64); seg_len[o] = np.diff(np.append(seg[o], mN))
    lane2, t02, mk2 = interleave(seg_len)
    pos_lane = np.empty(mN, np.int64); pos_k = np.empty(mN, np.int64)
    for sid in range(96):
        a, L_ = int(seg[sid]), int(seg_len[sid]); pos_lane[a:a + L_] = lane2[sid]; pos_k[a:a + L_] = t02[sid] + np.arange(L_)
    g2 = np.lexsort((pos_lane, pos_k))
    lines2 = (1 << 40) + (nd[g2] >> 4)
    caches = [(OrderedDict(), c) for c in CAPS]
    h1 = run(caches, lines1)
    h2 = run(caches, lines2)                          # cache state carried over
    kl = ~is_patch
    res = dict(id=i, m=m, K=int(K.sum()), N=mN, stretches=len(slen), kbytes=KB, order=ORD, rule=RULE, makespan1=mk1, makespan2=mk2,
               K_tab_KiB=int(K.sum()) * KB / 1024, N_tab_KiB=mN * 4 / 1024,
               p1K=dict(v=int(kl.sum()), h32k=int(h1[0][kl].sum()), h256k=int(h1[1][kl].sum()), h1m=int(h1[2][kl].sum())),
               p1patch=dict(v=int(is_patch.sum()), h32k=int(h1[0][is_patch].sum()), h256k=int(h1[1][is_patch].sum()), h1m=int(h1[2][is_patch].sum())),
               p2N=dict(v=mN, h32k=int(h2[0].sum()), h256k=int(h2[1].sum()), h1m=int(h2[2].sum())))
    return res

t0_ = time.time()
for i in ids:
    print(json.dumps(block(i)), flush=True)
print(f"# {len(ids)} blocks {time.time() - t0_:.1f} s", file=sys.stderr)
