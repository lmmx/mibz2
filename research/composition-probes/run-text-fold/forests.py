"""Runs -> maximal chains -> ordered merge/split forests -> a smaller labelled exchange.
Small executable specification. A shared grammar node carries a word, never an output address.
"""
from collections import Counter
from itertools import product
from fold import runs, plain, Path, expand


def forest(R, p, once=False, verbose=False):
    n = sum(w for c,w in R)
    if not 0 <= p < n:
        raise ValueError("origPtr")
    nodes, cost = [], Counter()

    def leaf(c):
        nodes.append((c,))
        return len(nodes)-1

    def glue(a, b):
        if a is None:
            return b
        if b is None:
            return a
        nodes.append((a, b, 1))
        return len(nodes)-1

    # A word is (grammar id, length, optional marked lane and byte offset).
    def cat(a, b):
        x, l, m = a
        y, h, k = b
        assert not (m and k)
        return glue(x,y), l+h, m or (k and (k[0], l+k[1]))

    empty = (None, 0, None)
    def word(x):
        return x.code, x.length, x.mark

    def shift(w, d):
        c,l,m = w
        return c,l,m and (m[0]+d,m[1])

    def sub(w, off, width):
        c,l,m = w
        return c,l,(m[0]-off,m[1]) if m and off <= m[0] < off+width else None

    end = [0]*257
    for c,w in R:
        end[c+1] += w
    for a in range(256):
        end[a+1] += end[a]
    arcs = []
    s = 0
    for c,w in R:
        arcs.append(Path(s,end[c],w,leaf(c),1,(p-s,0) if s <= p < s+w else None))
        s += w
        end[c] += w
    answer = None
    while arcs:
        cost['rounds'] += 1
        cost['arcs'] += len(arcs)
        source = sorted(range(len(arcs)), key=lambda i:arcs[i].s)
        target = sorted(range(len(arcs)), key=lambda i:arcs[i].t)
        head = {arcs[i].s:i for i in source}
        nxt = {}
        for i,x in enumerate(arcs):
            j = head.get(x.t)
            if j is not None and arcs[j].w == x.w:
                nxt[i] = j
        # A chain starts exactly at an unpaired source. Cycles can be repeated.
        seen, chains = set(), []
        for i in sorted(set(source)-set(nxt.values())) + source:
            if i in seen:
                continue
            j, w = i, empty
            while j not in seen:
                seen.add(j)
                w = cat(w,word(arcs[j]))
                if j not in nxt:
                    chains.append(Path(arcs[i].s,arcs[j].t,arcs[i].w,*w))
                    break
                j = nxt[j]
            else:
                assert i == j
                if w[2]:
                    answer = w[0],w[2][1]
        cost['chains'] += len(chains)
        if not chains:
            break
        # Simultaneous cuts delimit junctions. Skipped chains leave holes.
        left = sorted(range(len(chains)), key=lambda i:chains[i].t)
        right = sorted(range(len(chains)), key=lambda i:chains[i].s)
        start, stop, inc, out = {}, {}, [], []
        a = b = 0
        while a < len(left):
            lo = chains[left[a]].t
            assert lo == chains[right[b]].s
            g = len(inc)
            inc.append([])
            out.append([])
            le = re = lo
            while True:
                if le <= re:
                    i = left[a]
                    stop[i] = g,le-lo
                    inc[g].append(i)
                    le += chains[i].w
                    a += 1
                if re < le:
                    j = right[b]
                    start[j] = g,re-lo
                    out[g].append(j)
                    re += chains[j].w
                    b += 1
                if le == re:
                    break
            assert len(inc[g])+len(out[g]) > 2

        if verbose:
            print('arcs',arcs,'chains',chains,'inc',inc,'out',out)
        if once:
            # Complete the quotient with the generic interval join.
            return finish(chains, nodes, n, cost, answer)
        # Walk from each peak to the leaves, once on either side.
        # A peak is a mixed junction or a wire from a pure merge to a pure split.
        peaks = [(g,g,empty) for g in range(len(inc)) if len(inc[g])>1 and len(out[g])>1]
        for i,x in enumerate(chains):
            u,v = start[i][0],stop[i][0]
            if len(out[u])==1 and len(inc[v])==1:
                peaks.append((u,v,word(x)))
        base = {}
        size = 0
        for i,x in enumerate(chains):
            if len(out[start[i][0]])>1 and len(inc[stop[i][0]])>1:
                base[i] = size
                size += x.w
        cost['peaks'] += len(peaks)
        cost['valleys'] += len(base)
        cost['lanes'] += size
        if verbose:
            print('peaks',peaks,'valleys',base,'size',size)

        def leaves(g, up, w):
            # For an incoming leaf include its valley word. For an outgoing
            # leaf the valley word is paid by the next segment.
            pos = 0
            side = inc if up else out
            stack = [(g,w)]
            while stack:
                z, ctx = stack.pop()
                for i in reversed(side[z]):
                    x = chains[i]
                    off = (stop if up else start)[i][1]
                    c = sub(ctx,off,x.w)
                    if up:
                        c = cat(word(x),c)
                    elif i not in base:
                        c = cat(c,word(x))
                    if i in base:
                        stack.append((~i,c))
                    else:
                        stack.append(((start if up else stop)[i][0],c))
                while stack and stack[-1][0]<0:
                    neg, c = stack.pop()
                    i = ~neg
                    yield pos, i, c
                    pos += chains[i].w

        new = []
        for u,v,peak in peaks:
            lhs = list(leaves(u,True,peak))
            rhs = list(leaves(v,False,empty))
            a = b = 0
            while a<len(lhs):
                l,i,x = lhs[a]
                h,j,y = rhs[b]
                le,re = l+chains[i].w,h+chains[j].w
                z = max(l,h)
                w = min(le,re)-z
                assert w>0
                label = cat(sub(x,z-l,w),sub(y,z-h,w))
                new.append(Path(base[i]+z-l, base[j]+z-h, w,*label))
                a += le<=re
                b += re<=le
            assert b == len(rhs)
        assert size == sum(x.w for x in new)
        cost['overlays'] += len(new)
        if size >= sum(x.w for x in arcs) or cost['rounds']>=32:
            return finish(new,nodes,n,cost,answer)
        arcs = new
    assert answer
    cost['nodes'] = len(nodes)
    return nodes,answer,n,cost


def finish(paths,nodes,n,cost,answer):
    """Explicit fallback on residual paths, including no-progress forests."""
    by_s = sorted(paths,key=lambda x:x.s)
    from bisect import bisect_right
    starts = [x.s for x in by_s]
    if not answer:
        x = next(x for x in paths if x.mark)
        start = x.s+x.mark[0]
        offset = x.mark[1]
        row, k = start, None
        while True:
            v = by_s[bisect_right(starts,row)-1]
            assert 0 <= row-v.s < v.w
            if k is None:
                k = v.code
            else:
                nodes.append((k,v.code,1))
                k = len(nodes)-1
            cost['residual'] += 1
            row += v.t-v.s
            if row == start:
                break
        answer = k,offset
    cost['nodes'] = len(nodes)
    return nodes,answer,n,cost


if __name__ == '__main__':
    tests = 0
    for L,p in [(b'nnbaaa',3),(b'bbbbaaaa',2),(b'baaaaaaa',4),(b'abca',2),(b'ccbbbaaa',1)]:
        g=forest(runs(L),p,verbose=True)
        print(L,p,expand(*g),g)
    for alpha,bound in [(2,9),(3,7)]:
        for n in range(1,bound+1):
            for t in product(range(alpha),repeat=n):
                L=bytes(t)
                for p in range(n):
                    ref=plain(L,p)
                    for once in (True,False):
                        f=forest(runs(L),p,once)
                        assert expand(*f)==ref,(L,p,f,ref)
                        tests+=1
    print('exact',tests)
