"""Independent Python reference for SpiSpec.lean #guard witnesses (reconcile check).
Not derived from the checkpoint's code: own BWT, psi, first-return, cover guard, unrle1."""
import sys, json

def bwt(bs):
    n = len(bs); rots = sorted(range(n), key=lambda i: bs[i:] + bs[:i])
    L = [bs[(i + n - 1) % n] for i in rots]; p = rots.index(0)
    return L, p

def psi_tab(L):
    n = len(L); cnt = [0]*257
    for b in L: cnt[b+1] += 1
    for b in range(256): cnt[b+1] += cnt[b]
    F = sorted(L); psi = [0]*n; nxt = cnt[:]
    for i, b in enumerate(L):  # lf(i) = cnt[b] + rank ; psi = lf^-1
        psi[nxt[b]] = i; nxt[b] += 1
    return F, psi

def first_return(L, p, isSep, x):
    F, psi = psi_tab(L); n = len(L); cur = x; w = []
    for k in range(1, n + 1):
        w.append(F[cur]); cur = psi[cur]
        if cur == p or isSep(L[cur]): return cur, k, w
    return None

def xrows(L, p, isSep): return [x for x in range(len(L)) if x == p or isSep(L[x])]

def cover_ok(L, p, isSep):
    n = len(L)
    if not (p < n): return False
    xs = xrows(L, p, isSep); raw = sum(first_return(L, p, isSep, x)[1] for x in xs)
    taken = 0; cur = p
    for _ in range(len(xs)):
        taken += 1; cur = first_return(L, p, isSep, cur)[0]
        if cur == p: break
    return taken == len(xs) and raw == n

def single_cycle(L, p):
    F, psi = psi_tab(L); cur = psi[p]; k = 1
    while cur != p and k <= len(L): cur = psi[cur]; k += 1
    return k == len(L)

def spell(L, p, isSep):
    out = []; cur = p
    for _ in range(len(xrows(L, p, isSep))):
        y, k, w = first_return(L, p, isSep, cur); out += w; cur = y
    return out

def unrle1(bs):
    out = []; prev = 0; run = 0
    for b in bs:
        if run == 4: out += [prev]*b; prev = 0; run = 0
        elif run > 0 and b == prev: out.append(b); run += 1
        else: out.append(b); prev = b; run = 1
    return out

B = lambda s: list(s.encode()); C = 44; sep = lambda c: (lambda b: b == c)
res = {}
L, p = bwt(B("banana$")); res["g1"] = dict(L=L, p=p, ok=single_cycle(L, p) and cover_ok(L, p, sep(97)) and spell(L, p, sep(97)) == B("banana$"))
L, p = bwt(B("hello world!")); res["g2"] = dict(L=L, p=p, ok=xrows(L, p, sep(C)) == [p] and first_return(L, p, sep(C), p)[0] == p and first_return(L, p, sep(C), p)[2] == B("hello world!") and cover_ok(L, p, sep(C)))
L = [C]*4; res["g3"] = dict(ok=xrows(L, 0, sep(C)) == [0,1,2,3] and all(len(first_return(L,0,sep(C),x)[2]) == 1 for x in range(4)) and not cover_ok(L, 0, sep(C)))
L = [0xFF]; res["g4"] = dict(ok=single_cycle(L, 0) and cover_ok(L, 0, sep(C)) and spell(L, 0, sep(C)) == [0xFF])
o = [0xFF,0,0x80,1,0,0xFE,0xFF,0]; L, p = bwt(o); res["g5"] = dict(L=L, p=p, ok=single_cycle(L,p) and cover_ok(L,p,sep(0)) and spell(L,p,sep(0)) == o)
L = [1,0,2]; xs = xrows(L,0,sep(1)); res["g6"] = dict(xs=xs, raw=sum(first_return(L,0,sep(1),x)[1] for x in xs), ok=not cover_ok(L,0,sep(1)))
xs = xrows(L,0,sep(2)); res["g7"] = dict(xs=xs, raw=sum(first_return(L,0,sep(2),x)[1] for x in xs), ok=not cover_ok(L,0,sep(2)))
L = B("bcabbb,,,,a,aa,"); p = 7
F, psi = psi_tab(L)
# reconstruct text from (L,p) to show it is "ab,a,ab,b,ab,c,"
T = []; cur = p
for _ in range(len(L)): T.append(F[cur]); cur = psi[cur]
fr = {x: first_return(L, p, sep(C), x) for x in xrows(L, p, sep(C))}
pre7 = [x for x, v in fr.items() if v[0] == 7][0]
res["g8"] = dict(T=bytes(T).decode(), single=single_cycle(L,p), cover=cover_ok(L,p,sep(C)), allc=all(L[x]==C for x in fr),
    w7=bytes(fr[7][2]).decode(), w8=bytes(fr[8][2]).decode(), psiX7=fr[7][0], psiX8=fr[8][0], lfX7=pre7, w_lfX7=bytes(fr[pre7][2]).decode(),
    X=sorted(fr), psiX={x: fr[x][0] for x in sorted(fr)}, words={x: bytes(fr[x][2]).decode() for x in sorted(fr)})
w = [B("a,"),[C],[C],[C],[2,98]]; flat = sum(w, []); res["g9"] = dict(whole=unrle1(flat), local=sum((unrle1(x) for x in w), []), ok=unrle1(flat) != sum((unrle1(x) for x in w), []))
w = [B("aaaa,"), B("b,")]; flat = sum(w, []); res["g10"] = dict(len=len(unrle1(flat)), ok=unrle1(flat) == sum((unrle1(x) for x in w), []) and len(unrle1(flat)) == 50)
L1, p1 = bwt(B("ax,by,")); L2, p2 = bwt(B("az,by,"))
res["g11"] = dict(L1=bytes(L1).decode(), p1=p1, L2=bytes(L2).decode(), p2=p2, w1=bytes(first_return(L1,p1,sep(C),p1)[2]).decode(), w2=bytes(first_return(L2,p2,sep(C),p2)[2]).decode(),
    ok=single_cycle(L1,p1) and single_cycle(L2,p2) and first_return(L1,p1,sep(C),p1)[2] != first_return(L2,p2,sep(C),p2)[2])
print(json.dumps(res, indent=1, default=str))
print("ALL_OK", all(v.get("ok", True) for v in res.values()))
