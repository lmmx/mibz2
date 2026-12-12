import csv,sys
v=list(csv.DictReader(open(sys.argv[1])))
for a in ('tape','late'):
    w=[e for e in v if e['arm']==a]
    print(a,'sums',*(sum(int(e[i])for e in w)for i in ['m','starts','packets','issued']))
    print('min,max capacity',*(f(int(e['capacity']) for e in w)for f in (min,max)),'max table',max(int(e['table'])for e in w))
