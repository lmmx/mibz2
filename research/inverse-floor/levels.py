from collections import Counter
from csv import DictReader


def data(name):
    with open(name+'.tsv') as f:
        for raw in DictReader(f,delimiter='\t'):
            yield {k:int(x) for k,x in raw.items()}


blocks=list(data('levels'))
rows=list(data('levelheight'))
assert len(blocks)==431*3
for mode in range(3):
    print('layout',mode)
    a=[b for b in blocks if b['mode']==mode]
    assert sorted(b['block'] for b in a)==list(range(431))
    for k in list(blocks[0])[2:]:
        t=sorted(b[k] for b in a)
        large=sorted(b[k] for b in a if b['raw']>450000)
        print(k,sum(t),min(large),large[len(large)//2],max(t))
    print('height count max_class')
    for h in range(1,1+max(b['height'] for b in a)):
        x=[b for b in rows if b['mode']==mode and b['height']==h]
        print(h,sum(b['count'] for b in x),max(b['count'] for b in x))
    m=Counter()
    for b in rows:
        if b['mode']==mode:m[b['block']]+=b['count']
    assert all(b['requests']==m[b['block']] for b in a)
    assert all(b['widthbins']>=b['height'] for b in a)
