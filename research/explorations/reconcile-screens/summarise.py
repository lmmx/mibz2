"""Pool reconcile-screens' raw tables (results/*.tsv) into the figures the note cites."""
import csv, statistics as st, sys
from collections import defaultdict

PATS = ['"Q5"', 'enwiki', '"P31"', '\\n', '"Q42"']


def rows(p):
    return list(csv.DictReader(open(p), delimiter="\t"))


def blocks(build):
    r = rows(f"results/blocks-{build}.tsv")
    S = lambda k: sum(int(x[k]) for x in r) / 1e6
    scan, mtf, rank, srch, front, dec = (S(k) for k in ["scan_ns", "mtf_ns", "rank12_ns", "search_ns", "front_ns", "decode_ns"])
    print(f"## (1) blocks, {build}: 431 blocks, ms pooled (minima of 5)")
    print(f"scan {scan:.1f}  mtf {mtf:.1f}  rank12 {rank:.1f}  search4 {srch:.2f}  front {front:.1f}  decode_block {dec:.1f}")
    print(f"#3661 route/decode (scan excluded): {(mtf + rank + srch) / dec:.3f}  (mtf {mtf / dec:.3f}, rank {rank / dec:.3f})")
    print(f"scan+mtf {scan + mtf:.1f}  scan+front {scan + front:.1f}  ratio front/mtf {front / mtf:.3f}")
    print(f"scan+decode {scan + dec:.1f};  (scan+front)/(scan+decode) {(scan + front) / (scan + dec):.3f}")
    for p in PATS:
        ck, sr = S(f"ckpt_ns:{p}"), S(f"srch_ns:{p}")
        steps = [int(x[f"steps:{p}"]) for x in r if int(x["n"]) > 1000]
        kib = [float(x[f"kib:{p}"]) for x in r if int(x["n"]) > 1000]
        bad = sum(1 for x in r if x[f"bwt:{p}"] != x[f"run:{p}"])
        bwt = sum(int(x[f"bwt:{p}"]) for x in r)
        out = sum(int(x[f"out:{p}"]) for x in r)
        diff = sum(1 for x in r if x[f"bwt:{p}"] != x[f"out:{p}"])
        print(
            f"  {p:8} ckpt {ck:6.1f} srch {sr:5.2f} ms | (front+ckpt+srch)/decode {(front + ck + sr) / dec:.3f}"
            f" | incl. scan both sides {(scan + front + ck + sr) / (scan + dec):.3f}"
            f" | steps {min(steps)}-{max(steps)} kib {min(kib):.1f}-{max(kib):.1f}"
            f" | bwt=run disagreements {bad} | bwt {bwt} out {out} ({diff} blocks differ)"
        )


def whole(build):
    r = rows(f"results/whole-{build}.tsv")
    d = defaultdict(list)
    for x in r:
        d[x["route"]].append(float(x["ms"]))
    print(f"## (1) whole file, {build}: ms over {len(d['decode'])} reps (min / median / max)")
    for k, v in d.items():
        print(f"  {k:26} {min(v):8.1f} {st.median(v):8.1f} {max(v):8.1f}")


def settle(build):
    r = rows(f"results/settle-{build}.tsv")
    full = [x for x in r if int(x["n"]) > 1000]
    runt = [x for x in r if int(x["n"]) <= 1000]
    print(f"## (3) settle, {build}: µs a block; {len(full)} blocks > 1,000 B, {len(runt)} smaller")
    for k in ["settle_ns", "crc_ns", "settle_whole_ns", "crc_whole_ns"]:
        a = [int(x[k]) / 1e3 for x in r]
        f = [int(x[k]) / 1e3 for x in full]
        print(f"  {k:16} all-431 mean {st.mean(a):6.1f} | full mean {st.mean(f):6.1f} median {st.median(f):6.1f}")
    tot = sum(int(x["n"]) for x in r)
    print(f"  settle ns/B over all bytes {sum(int(x['settle_ns']) for x in r) / tot:.4f}; timer pair {full[0]['timer_pair_ns']} ns")


for b in sys.argv[1:] or ["default", "jcc"]:
    blocks(b)
    whole(b)
    settle(b)
    print()
