"""Rank placement for every component of weighted permutations and real BWT maps."""
from collections import Counter
from itertools import groupby, permutations, product


def place(succ, words, primary, order, n):
    """Return marked-cycle bytes, period, and counts of excluded rows/components."""
    jumps = [None] * len(succ)
    for x in order:
        if x == primary:
            continue
        y, length = succ[x], len(words[x])
        while jumps[y] is not None:
            assert y != jumps[y][0]  # a finished off-cycle component cannot have another predecessor
            y, extra = jumps[y]
            length += extra
        jumps[x] = y, length

    y, period = succ[primary], len(words[primary])
    steps = 0
    while y != primary:
        y, extra = jumps[y]
        period += extra
        steps += 1
        assert steps <= len(succ)
    assert period > 0

    position = [-2] * len(succ)
    position[primary] = period
    root_count = off_count = 0
    output = bytearray(min(period,n))
    def put(x, at):
        end = min(at + len(words[x]), len(output))
        if end > at:
            output[at:end] = words[x][:end-at]
    put(primary,0)
    for x in reversed(order):
        if x == primary:
            continue
        y, length = jumps[x]
        if x == y or position[y] == -1:
            root_count += x == y
            off_count += 1
            position[x] = -1
        else:
            assert position[y] >= length
            position[x] = position[y] - length
            put(x,position[x])
    if len(output) != n:
        output = (output * ((n + period-1)//period))[:n]
    return bytes(output), period, off_count, root_count


def check_graph(succ, words, primary, order, n):
    cycle = []
    x = primary
    while not cycle or x != primary:
        cycle.append(x)
        x = succ[x]
    marked = b''.join(words[x] for x in cycle)
    actual, period, off, roots = place(succ,words,primary,order,n)
    assert actual == (marked*((n+len(marked)-1)//len(marked)))[:n]
    assert period == len(marked) and off == len(succ)-len(cycle)
    seen = set(cycle)
    expected_roots = 0
    for x in range(len(succ)):
        if x not in seen:
            expected_roots += 1
            while x not in seen:
                seen.add(x); x=succ[x]
    assert roots == expected_roots
    return actual,period,off


def abstract():
    total = shorter = 0
    for m in range(1,7):
        ranks = tuple(range(m))
        for succ in permutations(ranks):
            words = [bytes([65+x])*(1+(7*x)%5) for x in ranks]
            for primary in ranks:
                for order in set((ranks,ranks[::-1],succ)):
                    for n in (1,sum(map(len,words)),2*sum(map(len,words))+1):
                        _,p,off=check_graph(succ,words,primary,order,n)
                        total+=1
                        shorter+=p<n and off>0
    print('arbitrary weighted permutations:',total,'checks;',shorter,'short-period checks with excluded rows')


def columns():
    totals=Counter()
    for sigma,max_n in ((2,10),(3,7)):
        for n in range(1,max_n+1):
            for last in product(range(sigma),repeat=n):
                first=sorted(last)
                psi=sorted(range(n),key=last.__getitem__)
                start=0; widths=[0]*n
                for _,run in groupby(last):
                    width=sum(1 for _ in run)
                    widths[start:start+width]=[width]*width
                    start+=width
                for primary in range(n):
                    x=primary; expected=bytearray()
                    for _ in range(n):
                        expected.append(first[x]);x=psi[x]
                    for limit in (1,16):
                        rows=[r for r in range(n) if r==primary or widths[r]<=limit]
                        index={r:i for i,r in enumerate(rows)}
                        succ=[]; words=[]
                        for r in rows:
                            word=bytearray([first[r]]);y=psi[r]
                            while y not in index:
                                word.append(first[y]);y=psi[y]
                            succ.append(index[y]);words.append(bytes(word))
                        assert sorted(succ)==list(range(len(rows)))
                        order=sorted(range(len(rows)),key=lambda i:(last[rows[succ[i]]],rows[succ[i]]))
                        actual,p,off=check_graph(succ,words,index[primary],order,n)
                        assert actual==expected
                        totals['checks']+=1
                        totals['short']+=p<n
                        totals['off']+=off>0
                        totals['omitted']+=sum(map(len,words))<n
                        totals['partial']+=n%p!=0
    print('binary/ternary BWT columns:',dict(totals))


if __name__=='__main__':
    abstract()
    columns()
    # Repeat the encoded period before RLE1: the fifth A is the byte value 65.
    encoded,period,_,_=place([0],[b'A'],0,[0],5)
    assert period==1 and encoded==b'AAAAA' and 4+encoded[4]==69
    print('one-byte marked cycle, five encoded rows, 69 final bytes')
