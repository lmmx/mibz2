"""Reconcile: second-cycle witnesses for the W2 chase guard. eBWT{A, C}: A = 1100 comma words (holds p), C = a small
comma text (few X rows, likely holding none of the consumer's 96 chase anchors). sum tau == n (every cycle holds X
rows), Psi_X has two cycles. Appends cases 50.. to OUTDIR/synth/manifest.tsv (written by w2_guard_synth.py)."""
import os, random, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import w2_guard_synth as G
out = os.path.join(sys.argv[1], "synth")
r2 = random.Random(7)
A = b",".join(bytes(r2.choice(b"abcdefgh") for _ in range(r2.randint(1, 9))) for _ in range(1100)) + b","
smalls = [b"zq,", b"qq,r,", b"xyz,w,", b"hhh,gg,f,", b"ab,abc,", b"pp,", b"zzzz,y,", b"a,b,c,d,e,"]
with open(os.path.join(out, "manifest.tsv"), "a") as m:
    for k, C in enumerate(smalls):
        i = 50 + k
        L, p = G.ebwt([A, C])
        n = len(L); T = G.ref_decode(L, p)
        open(os.path.join(out, f"b{i:04d}.L"), "wb").write(L); open(os.path.join(out, f"b{i:04d}.T"), "wb").write(T)
        r = 1 + sum(1 for j in range(1, n) if L[j] != L[j - 1])
        m.write(f"{i}\t{i}\t{n}\t{p}\t0\t{r}\t0\n")
        print(f"case {i}: n {n} p {p} V {sum(1 for j in range(n) if L[j]==44 or j==p)} psi-cycles {G.cycles(L)} :: eBWT{{A 1100 comma words, C = {C!r}}}")
