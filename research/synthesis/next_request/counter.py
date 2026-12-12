import itertools
def examine(s):
 n=len(s)
 order=sorted(range(n),key=lambda i:s[i:]+s[:i])
 ranks=[order.index((i+1)%n) for i in range(n)]
 L=''.join(s[(i-1)%n] for i in order)
 start=order.index(0)
 if len({s[i:]+s[:i]for i in order})<n:return
 cut=lambda j: j==0 or L[j-1]!=L[j] or start in (j,j-1)
 r=[sum(map(cut,range(j+1)))for j in ranks]
 a={r.index(k)for k in r}
 # An earlier occurrence of material between consecutive first visits?
 f=[0]*n
 for i in range(n):
    if i in a:continue
    for j in range(i,n):
        if j in a:break
        w=s[i:j+1]
        pre=s.find(w)<i
        foreign=any(any(k in a for k in range(t,t+len(w))) for t in range(n-len(w)+1)if s[t:t+len(w)]==w)
        cyclic=any(any((k%n) in a for k in range(t,t+len(w))) for t in range(n)if (s+s)[t:t+len(w)]==w)
        if not pre or not foreign or not cyclic:yield ('prior' if not pre else '')+(' finite' if not foreign else '')+(' ring' if not cyclic else ''),L,start,s,r,sorted(a),w,i
seen=set()
for n in range(1,16):
 for p in itertools.product('ab',repeat=n):
    for x in examine(''.join(p)):
        for z in x[0].split():
            if z not in seen:print(z,*x[1:]);seen.add(z)
        if len(seen)==3:quit()
