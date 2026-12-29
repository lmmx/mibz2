import csv,sys
for file in sys.argv[1:]:
    rows=[tuple(map(int,r[1:])) for r in csv.reader(open(file)) if r[0]=='extent']
    m,q,p,v=map(sum,zip(*rows))
    cover=sum(min(a,b) for _,a,b,_ in rows)
    assert p<=v and m*2<=p and m*2<=q
    print(file,len(rows),'m',m,'queue',q,'page bound',p,'queue+page',q+p,'overlap',cover,'coverage',round(cover/p,6),'saving',round(cover/(p+q),6),'reserved',max(x[3] for x in rows))
