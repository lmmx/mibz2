"""sanity: openc.links (runs + p only) vs the oracle tour and block-costs.tsv. usage: python3 sanity.py IDS"""
import csv, sys, time, json
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R4/checks/offset-rule-visits")
import blocks as B
import openc
costs = {r["block"]: r for r in csv.DictReader(open("/home/user/mibz2/research/cost-map/results/block-costs.tsv"), delimiter="\t")}
for i in map(int, sys.argv[1:]):
    t0 = time.time()
    b = B.load(i)
    lk = openc.links(b.L, b.p)
    m = lk["m"]
    R = b.open_retained()
    rows_d = np.flatnonzero(R)
    trows, tt, tl = b.tour(R)
    D = np.full(b.n, -1, np.int64); D[rows_d] = np.arange(m)
    trk = D[trows]
    succ_or = np.empty(m, np.int64); succ_or[trk] = np.roll(trk, -1)
    ell_or = np.empty(m, np.int64); ell_or[trk] = tl
    t_or = np.empty(m, np.int64); t_or[trk] = tt
    ok_succ = bool((succ_or == lk["succ"]).all())
    ok_ell = bool((ell_or == lk["ell"]).all())
    # word bytes of every row's code == T at the row's time (oracle compare)
    T = b.T
    bad = 0
    for a in range(0, m, 7):
        wd = lk["code_word"][int(lk["code"][a])]
        if bytes(T[t_or[a]:t_or[a] + len(wd)]) != wd:
            bad += 1
    c = costs[str(i)]
    print(json.dumps(dict(id=i, m=m, m_tsv=int(c["m"]), bands=lk["bands"], bands_tsv=int(c["bands"]),
          short=lk["bands_short"], short_tsv=int(c["bands_short"]), long=lk["bands_long"], long_tsv=int(c["bands_long"]),
          steps=lk["steps"], steps_tsv=int(c["steps"]), ok_succ=ok_succ, ok_ell=ok_ell, word_bad=bad,
          n_codes=lk["n_codes"], secs=round(time.time() - t0, 1))), flush=True)
