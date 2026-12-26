"""Checker's own witness generator + cycle analyzer (independent of the readers' and reconciler's scripts).
psi = stable argsort of L (equal bytes keep row order), F = L[psi], reference T = n psi steps from p.
usage: python3 -I witness.py gen OUTDIR      -> writes OUTDIR/synth/{manifest.tsv,b0901..b0904.{L,T}}
       python3 -I witness.py analyze DIR ID [ID...]"""
import os, random, sys
import numpy as np

def ebwt(words):
    # omega-order sort of all rotations of distinct primitive words; key = rotation repeated to length > a + b
    K = sum(len(w) for w in words) + 2
    rows = []
    for wi, w in enumerate(words):
        m = len(w)
        for s in range(m):
            rot = w[s:] + w[:s]
            key = (rot * (K // m + 2))[:K]
            rows.append((key, wi, s, w[s - 1]))   # L byte = byte preceding the rotation start in its own word
    rows.sort(key=lambda t: (t[0], t[1], t[2]))
    L = bytes(t[3] for t in rows)
    p = next(i for i, t in enumerate(rows) if t[1] == 0 and t[2] == 0)
    return L, p

def ref_decode(L, p):
    Lb = np.frombuffer(L, dtype=np.uint8); psi = np.argsort(Lb, kind="stable"); F = Lb[psi]
    out = np.empty(len(L), np.uint8); x = p
    for t in range(len(L)):
        out[t] = F[x]; x = psi[x]
    return out.tobytes()

def comma_text(rng, nwords):
    out = []
    for _ in range(nwords):
        k = rng.randint(1, 8)
        w = bytes(rng.choice(b"abcdefghijklmnopqrstuvwxyz") for _ in range(k))
        out.append(w)
    return b",".join(out) + b","

def plain_text(rng, n):
    return bytes(rng.choice(b"abcdefghijklmnopqrstuvwxyz") for _ in range(n))

def gen(out):
    rng = random.Random(20261226)
    d = f"{out}/synth"; os.makedirs(d, exist_ok=True)
    A = comma_text(rng, 1500); A2 = comma_text(rng, 1400); B = plain_text(rng, 4000)
    cases = {901: [A, B],          # X1: second cycle comma-free, p on A's cycle
             902: [A, A2],         # X2: two cycles, both with commas
             903: [B + b"q", A]}   # X1/X2 hybrid: p's cycle comma-free (X on p's cycle = {p} only)
    rows = ["ord\tidx\tn\tprimary\tcrc\truns\trecords"]
    for cid, ws in cases.items():
        L, p = ebwt(ws)
        T = ref_decode(L, p)
        open(f"{d}/b{cid:04d}.L", "wb").write(L); open(f"{d}/b{cid:04d}.T", "wb").write(T)
        runs = 1 + sum(1 for i in range(1, len(L)) if L[i] != L[i - 1])
        rows.append(f"{cid}\t{cid}\t{len(L)}\t{p}\t0\t{runs}\t0")
    open(f"{d}/manifest.tsv", "w").write("\n".join(rows) + "\n")
    print("wrote", list(cases))

def analyze(d, cid, sep=44):
    man = {int(l.split("\t")[0]): l.split("\t") for l in open(f"{d}/manifest.tsv") if l[0].isdigit()}
    n, p = int(man[cid][2]), int(man[cid][3])
    L = open(f"{d}/b{cid:04d}.L", "rb").read(); assert len(L) == n
    Lb = np.frombuffer(L, dtype=np.uint8); psi = np.argsort(Lb, kind="stable")
    inX = (Lb == sep); inX[p] = True
    cyc = np.full(n, -1); clen = []; cx = []
    for s in range(n):
        if cyc[s] >= 0: continue
        c = len(clen); x = s; k = 0; nx = 0
        while cyc[x] < 0:
            cyc[x] = c; k += 1; nx += int(inX[x]); x = psi[x]
        clen.append(k); cx.append(nx)
    V = int(inX.sum())
    sum_tau = sum(l for l, x in zip(clen, cx) if x > 0)          # sum over X of first-return time
    chase = cx[cyc[p]]                                            # Psi_X steps from p back to p
    T = ref_decode(L, p)
    print(f"case {cid}: n {n} p {p} V {V} cycles {len(clen)} (lengths {sorted(clen, reverse=True)[:4]}, X rows per cycle "
          f"{[x for _, x in sorted(zip(clen, cx), reverse=True)][:4]}); sum_tau {sum_tau} {'==' if sum_tau == n else '<'} n; "
          f"chase taken {chase} {'==' if chase == V else '<'} V; p-cycle length {clen[cyc[p]]}; T==ref {open(f'{d}/b{cid:04d}.T','rb').read()==T}")
    print(f"   -> psi-cover sum guard {'PASSES' if sum_tau == n else 'FIRES'}; chase single-cycle guard {'PASSES' if chase == V else 'FIRES'}")

if __name__ == "__main__":
    if sys.argv[1] == "gen": gen(sys.argv[2])
    else:
        for c in sys.argv[3:]: analyze(sys.argv[2], int(c))
