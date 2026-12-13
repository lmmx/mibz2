import csv,statistics as s,sys
arms='SFBPUW'
x=list(csv.DictReader(open(sys.argv[1]if len(sys.argv)>1 else 'time.csv')))
data={}
for r in x:
    j=int(r['round']);i=int(r['slot'])
    assert r['mode']==arms[([0,1,5,2,4,3][i]+max(j,0))%6]
    data[j,r['mode']]=[int(r[k])for k in ('wall','first','ordered','thread_ns')]
N=max(j for j,m in data)+1
assert N>0 and len(x)==6*(N+1)==len(data)
def values(m,k):return [data[j,m][k]for j in range(N)]
def median(a):return round(s.median(a),5)
print('n',N,'rounds')
print('mode wall first ordered cpuMs ratios wall first ordered cpu relative F, then relative S, wins F S')
for m in arms:
    print(m,*(round(median(values(m,k))/1e6,5)for k in range(4)),
          *(median([a/b for a,b in zip(values(m,k),values(c,k))])for c in 'FS'for k in range(4)),
          *(sum(a<b for a,b in zip(values(m,0),values(c,0)))for c in 'FS'))
for m,c in ('BF','PB','UP','UF','WF','US'):
    q=sorted(a/b for a,b in zip(values(m,0),values(c,0)))
    print(m,c,'median',median(q),'second to penultimate',round(q[1],5),round(q[-2],5),'wins',sum(a<1 for a in q))
