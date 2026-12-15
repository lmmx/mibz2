import sys,statistics as st,math
for f in sys.argv[1:]:
 data=[r.split()for r in open(f)if r.strip()]
 arms=sorted({x[0]for x in data})
 w=len(arms);n=len(data)//w
 print(f,n)
 assert len(data)%w==0 and len({tuple(r[3:5]) for r in data})==1
 rs=[{r[0]:[int(x)for x in r[1:]] for r in data[i:i+w]}for i in range(0,len(data),w)]
 assert all(sorted(r)==arms for r in rs)
 t={5:2.776,6:2.571,8:2.365,10:2.262,12:2.201,16:2.131,20:2.093,24:2.069,30:2.045,32:2.040,36:2.030,40:2.023}.get(n,float('nan'))
 for a in arms:
    v=[st.median(r[a][i] for r in rs)for i in range(9)]
    print(a,'api+sum ms',round(v[0]/1e6,3),round(v[1]/1e6,3),'minflt majflt usr sys THP_KiB',*v[4:])
    for b in ['stock:0','stock+h:0','owned:42','owned+h:42','owned:0','owned+h:0']:
        if b not in arms or b==a:continue
        print(' vs',b,end=' ')
        for k in [0,1]:
            ratios=[math.log(r[a][k]/r[b][k])for r in rs]
            m=st.mean(ratios);h=t*st.stdev(ratios)/math.sqrt(n)
            print(*[round(math.exp(v),4)for v in [m,m-h,m+h]],end='  ')
        print()
