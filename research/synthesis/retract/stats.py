import csv,statistics as st,sys
a={}
blocks={}
for r in csv.DictReader(open(sys.argv[1])):
    b={k:int(v) for k,v in r.items()}
    a.setdefault((b['kind'],b['d']),[]).append(b)
    blocks[b['block']]=b
print('blocks',len(blocks),'trailing equal group covers all extras + last',sum(r['eq']>r['pad'] for r in blocks.values()))
print('kind d blocks unique unique-depth Wmedian Wmax gap-med fixed-end-index match-total/depth % median-max-match looks/depth')
for (k,d),v in sorted(a.items()):
    def f(name):return [x[name] for x in v]
    def s(name):return sum(f(name))
    def m(name):return st.median(f(name))
    print(k,d,len(v),f('width').count(1),m('last_unique'),m('width'),max(f('width')),m('span'),s('frozen'),
          '%d/%d %.3f%%'%(s('matching'),s('depth'),100*s('matching')/s('depth')),m('matching'),max(f('matching')),'%.2f'%(s('access')/s('depth')))
