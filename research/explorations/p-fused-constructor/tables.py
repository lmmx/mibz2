"""Re-read real Huffman lengths, selector use and bit locations independently."""
from pathlib import Path
import sys
from collections import Counter

def header(data, start):
    at = start
    def get(n):
        nonlocal at
        left = at % 8
        p = at//8
        at += n
        return (int.from_bytes(data[p:(at+7)//8], 'big') >> (-at%8)) & ((1<<n)-1)
    assert get(48) == 0x314159265359
    get(32)
    assert get(1)==0
    get(24)
    count=sum(get(16).bit_count() for _ in range(get(16).bit_count()))
    alpha=count+2
    tables, selectors = get(3), get(15)
    order=list(range(tables))
    used=set()
    for _ in range(selectors):
        n=0
        while get(1):
            n+=1
        order.insert(0,order.pop(n))
        used.add(order[0])
    for t in range(tables):
        k=get(5)
        lens=[]
        for _ in range(alpha):
            while get(1):
                k+=1-2*get(1)
            assert 1<=k<=20
            lens.append(k)
        if t in used:
            yield t,lens

w=Path(sys.argv[1])
d=w/'results/tables'
d.mkdir(exist_ok=True)
for s,path in [('wikidata','corpora/wikidata.bz2'),('h06','target/cfe-join/in/h06.bz2')]:
    raw=Path(path).read_bytes()
    with (d/(s+'.txt')).open('w') as f:
        for line in (w/'results'/(s+'.blocks')).read_text().splitlines():
            i,level,at,ns,nl,rows,_=map(int,line.split())
            for t,lens in header(raw,at):
                print(i,rows,t,bytes(lens).hex(),file=f)
