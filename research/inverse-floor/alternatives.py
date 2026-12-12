import csv,statistics,sys
P=sys.argv[1] if len(sys.argv)>1 else 'alternatives'
r=[{k:int(v) for k,v in row.items() if k!='selections'} for row in csv.DictReader(open(P+'.tsv'),delimiter='\t')]
s=[z for z in r if z['flips']]
def median(x): return round(statistics.median(x),6)
def tot(rows,k):return sum(t[k] for t in rows)
print('tested',len(r),'verified',len(s),'missing',[t['block'] for t in r if not t['flips']])
print('decoded and altered',tot(s,'bytes'),tot(s,'altered'),'prefix withheld',tot(s,'bytes')-tot(s,'firstout'))
for k in ('bits','symbols','matches','flips','letters','codes','resize','groups','changed_bits','u64s','lines','firstout','altered'):
    v=[x[k] for x in s]
    print(k,sum(v),min(v),median(v),max(v))
for a,b in [('firstbit','bits'),('firstout','bytes'),('altered','bytes'),('codes','symbols'),('changed_bits','bits')]:
    v=[z[a]/z[b] for z in s]
    print(a+'/'+b,min(v),median(v),max(v))
print('payload_cut qualified first_tenth first_percent exposure_after_first exposure_all')
for c in [0,.5,.6,.7,.75,.8,.85,.9,.95]:
    v=[z for z in s if z['firstbit']>=c*z['bits']]
    print(c,len(v),sum(x['firstout']<.1*x['bytes'] for x in v),sum(x['firstout']<.01*x['bytes'] for x in v),tot(v,'bytes')-tot(v,'firstout'),tot(v,'altered'))
print('last prefix changes',[(x['block'],round(x['firstbit']/x['bits'],4),x['firstout']) for x in sorted(s,key=lambda z:-z['firstbit']/z['bits'])[:6]])
