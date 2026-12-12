import csv,collections
s=collections.defaultdict(collections.Counter)
for r in csv.DictReader(open('burst.tsv'),delimiter='\t'):
    g=s[int(r['h']),int(r['w']),r['mode']]
    for k,v in r.items():
        if k!='mode':g[k]+=int(v)
print("h w mode     look   hits   unit    classes  words    row%   ref%")
for (h,w,x),g in s.items():
    if x=='whole' and w==2:print(h,'H',g['H'],'visits',g['visits'],'suffix',g['suffix'],'bands',g['bands'])
    print(h,w,x,*(g[k] for k in ['look','hits','unit','classes','words']),f"{100*g['cover']/(g['n']-g['m']):.1f}",f"{100*g['force']/g['visits']:.1f}")
