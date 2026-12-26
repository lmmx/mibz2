"""Q3: exact counts for pricing bodies B1 (coherent-band arithmetic resume) and B2/B2f (construction-time
doubled links on all band edges / on fanout-1 bands). E0 on captures; oracle-derived, analysis only.

Per block (x1 TRAIN):
  bits            ceil(log2 m) (17 or 18); stop = min(2^(31-bits)-1... as shipped: min(u32::MAX >> bits, 65535))
  edges           distinct (band, next band) pairs = pair codes needed by band-pair doubling
  wpairs          distinct (word, next word) content pairs (interned alternative)
  incid           distinct (band(y), L[y]) incidences over retained y = window opens of a monotone per-byte merge
  jw_full         J-walk visits with every row doubled except predecessors of the 96 anchors
  jw_fan1         J-walk visits with rows of fanout-1 bands doubled (window-local second read)
  coh_hops        visits whose band is coherent (successor row = row + per-band delta): hops a band-level walk
                  can take without a link load
Usage: python3 q3.py ID [ID...]
"""
import sys, json
import numpy as np
HERE = __file__.rsplit("/", 1)[0]
ROOT = HERE.rsplit("/waves/", 1)[0]
sys.path.insert(0, ROOT + "/tools"); sys.path.insert(0, ROOT + "/census"); sys.path.insert(0, HERE)
import blocks as B
import bands as BD
from q2 import word_ids, SSET


def jwalk(elig, anchor_t):
    """visits of the doubled walk: from each anchor time, step 2 if elig[t] and t+1 is not an anchor and
    t+1 < next anchor, else step 1. Cyclic tape of length m, anchors sorted times."""
    m = len(elig)
    is_anchor = np.zeros(m + 1, bool); is_anchor[anchor_t] = True; is_anchor[m] = True  # wrap handled below
    visits = 0
    el = elig.tolist(); an = is_anchor.tolist()
    t = 0
    # start at time 0 (the primary is an anchor: root's rank is anchor 0)
    while t < m:
        visits += 1
        if el[t] and t + 1 < m and not an[t + 1]:
            t += 2
        else:
            t += 1
    return visits


def one(i):
    b = B.load(i, SSET)
    mask = b.open_retained()
    rows, t, lens = b.tour(mask)
    m = len(rows); n = b.n
    w = word_ids(b, t, lens)
    srt, nxt, wst, wl = BD.first_return(b, mask)
    rank = np.full(n, -1, np.int64); rank[srt] = np.arange(m)
    r = rank[rows]
    w_r = np.empty(m, np.int64); w_r[r] = w
    cont = np.zeros(m, bool)
    cont[1:] = (w_r[1:] == w_r[:-1]) & (nxt[1:] == nxt[:-1] + 1)
    band_r = np.cumsum(~cont) - 1
    Bn = int(band_r.max()) + 1
    nR = np.empty(m, np.int64); nR[r] = np.roll(r, -1)
    tb = band_r[nR]
    edges = len(np.unique(band_r * Bn + tb))
    W = int(w.max()) + 1
    wpairs = len(np.unique(w_r * W + w_r[nR]))
    Lr = b.L[srt].astype(np.int64)
    incid = len(np.unique(band_r * 256 + Lr))
    bits = max(1, int(np.ceil(np.log2(m))))
    stop = min((2**32 - 1) >> bits, 65535)
    # fanout and coherence per band
    up = np.unique(band_r * Bn + tb)
    fan = np.bincount(up // Bn, minlength=Bn)
    same_tb = np.ones(m, bool); same_tb[1:] = tb[1:] == tb[:-1]
    transl = np.ones(m, bool); transl[1:] = nR[1:] == nR[:-1] + 1
    inner = cont.copy()
    bad = inner & ~(same_tb & transl)
    badb = np.bincount(band_r[bad], minlength=Bn) > 0
    coh = ~badb[band_r]                        # per R-rank
    # anchors: 96 at R-ranks (root + i*m/96) % m, root = R-rank of p (time 0)
    root = int(r[0])
    at_r = np.array([(root + (k * m) // 96) % m for k in range(96)])
    tpos = np.empty(m, np.int64); tpos[r] = np.arange(m)
    anchor_t = np.sort(tpos[at_r])
    elig_full = np.ones(m, bool)
    # per-visit (time order) word lengths and next lengths
    lt = lens; ln_ = np.roll(lens, -1)
    elig_s16 = (lt + ln_ <= 16)                  # both short and the joined word fits a 16 B inline slot
    elig_ll = (lt == 1) & (ln_ == 1)             # literal-literal (psi-closure-decay class)
    # pair codes needed by short16 doubling: distinct (band, next band) among eligible rows; and those that
    # are not literal-literal (literal-literal pairs can use arithmetic codes)
    bt = band_r[r]; btn = np.roll(bt, -1)
    e_s16 = len(np.unique((bt * Bn + btn)[elig_s16]))
    e_s16_nonll = len(np.unique((bt * Bn + btn)[elig_s16 & ~elig_ll]))
    w_s16_nonll = len(np.unique((w * W + np.roll(w, -1))[elig_s16 & ~elig_ll]))
    # Open-like base dictionary size: 256 literals + one inline code per short (2..16 B) maximal band +
    # distinct LONG words
    blen = np.zeros(Bn, np.int64); blen[band_r] = wl
    base_codes = 256 + int(((blen >= 2) & (blen <= 16)).sum()) + len(np.unique(w[lens > 16]))
    elig_fan1 = (fan[band_r] == 1)[r]          # per visit time
    out = dict(id=i, m=m, bits=bits, stop=stop, bands=Bn, edges=edges, wpairs=wpairs, incid=incid,
               base_codes=base_codes, e_s16=e_s16, e_s16_nonll=e_s16_nonll, w_s16_nonll=w_s16_nonll,
               elig_s16=int(elig_s16.sum()), elig_ll=int(elig_ll.sum()),
               jw_s16=jwalk(elig_s16, anchor_t), jw_ll=jwalk(elig_ll, anchor_t),
               jw_full=jwalk(elig_full, anchor_t), jw_fan1=jwalk(elig_fan1, anchor_t),
               coh_hops=int(coh.sum()), fan1=int((fan[band_r] == 1).sum()))
    return out


if __name__ == "__main__":
    for i in map(int, sys.argv[1:]):
        print(json.dumps(one(i)), flush=True)
