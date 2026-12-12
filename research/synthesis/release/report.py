import csv,collections,statistics as st,sys
d=collections.defaultdict(list)
for row in csv.DictReader(open(sys.argv[1])):
    r={k:int(v)for k,v in row.items()}
    d[r['mode'],r['gate']].append(r)
modes=sorted({m for m,g in d})
def report(G):
    a=sum(r['delivered'] for r in G)
    p=sum(r['prefix']for r in G)
    b=sum(r['backRaw']for r in G)
    k=sorted(r['delivered']for r in G)
    return a,p,b,k[len(k)//2],sum(v>=1024 for v in k),sum(r['segments'] for r in G)
def distribution(A):
    k=sorted(A);n=len(k)
    return k[n//10],k[n//2],k[n*9//10]
def scale(G,c):return ' '.join(f'{z:.7f}'for z in distribution([r[c]/r['m'] for r in G]))
one=d[-1,0]
print('blocks',len(one),'first range total',sum(r['firstEnd'] for r in one),'contains mark',sum(r['markRow']<r['firstEnd'] for r in one),
      'mark part end 10/50/90',scale(one,'markEnd'))
print('mode gate sum_delivered sum_words sum_backRaw median_delivered count_ge_1k completed_segments')
for mode in modes:
    for gate in (0,100,1000,5000,7500,9000,9900,9990,9999,-2,-1,10000):
        G=d[mode,gate]
        assert len(G)==233
        print(mode,gate,*report(G))
print('mode groups quantity 10/50/90')
for mode in modes:
    G=d[mode,0]
    for c in ('r64','r1K','r64K','rhalf','rall'):
        print(mode,sum(r['groups']for r in G),c,scale(G,c))
