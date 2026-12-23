"""Per-block word-stream features for all 233 Open blocks (plain Python + numpy).
word = bytes between consecutive thin-row visits in tour order (the return word); LONG = len > 16."""
import sys, numpy as np, multiprocessing as mp
sys.path.insert(0, '/home/user/mibz2/research/explorations/ground-up-decoder')
import bz
CORP = '/home/user/mibz2/corpora/wikidata.bz2'
def block_features(args):
    path, bitpos, tag = args
    data = open(path, 'rb').read()
    b = bz.decode_block(data, bitpos); L = b['L']; n = len(L)
    ch = np.flatnonzero(L[1:] != L[:-1]) + 1; st = np.concatenate(([0], ch)); ln = np.diff(np.concatenate((st, [n])))
    runid = np.repeat(np.arange(len(ln)), ln); thin = (ln <= 16)[runid]
    psi = np.argsort(L, kind='stable').tolist(); F = np.sort(L)
    p = psi[b['orig']]; rows = [0] * n
    for t in range(n):
        rows[t] = p; p = psi[p]
    rows = np.array(rows); text = F[rows]
    tt = np.flatnonzero(thin[rows])              # text positions of thin visits
    lens = np.diff(np.concatenate((tt, [n])))     # word length of each thin visit (tour order)
    # content ids
    ids = {}; wid = np.empty(len(tt), dtype=np.int64)
    tb = bytes(text)
    for i, (s, l) in enumerate(zip(tt.tolist(), lens.tolist())):
        if l > 16:
            k = tb[s:s + l]; wid[i] = ids.setdefault(k, len(ids))
        else:
            wid[i] = -1
    return dict(tag=tag, n=n, m=int(thin.sum()), runs=len(ln), strips=int((ln > 16).sum()), words=len(tt), lens=lens.astype(np.int32), wid=wid, nlong_distinct=len(ids),
                rle1=int(sum(1 for _ in ())))
def blocks(path, minbits=8 * 30000):
    data = open(path, 'rb').read(); bl = bz.find_blocks(data)
    sizes = [(bl[i + 1] if i + 1 < len(bl) else len(data) * 8) - x for i, x in enumerate(bl)]
    return [(path, bl[i], i) for i, s in enumerate(sizes) if s > minbits]
if __name__ == '__main__':
    path = sys.argv[1]; out = sys.argv[2]
    args = blocks(path)
    if len(sys.argv) > 3: args = args[::int(sys.argv[3])]
    with mp.Pool(4) as pool: res = pool.map(block_features, args, chunksize=2)
    np.save(out, np.array(res, dtype=object), allow_pickle=True)
    print(len(res), 'blocks ->', out)
