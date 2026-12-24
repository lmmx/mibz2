def opt(lines, C):
    N = len(lines); o = np.argsort(lines, kind='stable')
    nxt = np.full(N, N + 1, np.int64); same = lines[o[1:]] == lines[o[:-1]]
    nxt[o[:-1][same]] = o[1:][same]
    res = {}; heap = []; miss = 0
    for ln, nu in zip(lines.tolist(), nxt.tolist()):
        if ln in res:
            res[ln] = nu; heapq.heappush(heap, (-nu, ln)); continue
        miss += 1
        if len(res) >= C:
            while True:
                a, c = heapq.heappop(heap)
                if res.get(c) == -a: del res[c]; break
        res[ln] = nu; heapq.heappush(heap, (-nu, ln))
    return miss

def lru(lines, C):
    d = OrderedDict(); miss = 0
    for ln in lines.tolist():
        if ln in d: d.move_to_end(ln)
        else:
            miss += 1; d[ln] = 1
            if len(d) > C: d.popitem(last=False)
    return miss

def interleave(dseq, K):
    m = len(dseq); cuts = [k * m // K for k in range(K + 1)]
    segs = [dseq[cuts[k]:cuts[k + 1]] for k in range(K)]
    L = max(len(s) for s in segs); out = []
    for j in range(L):
        for s in segs:
            if j < len(s): out.append(s[j])
    return np.array(out, np.int64)

