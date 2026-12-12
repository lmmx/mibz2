import csv,sys
for p in sys.argv[1:] or ['finish.csv']:
    rows=[{k:int(v) for k,v in r.items()}for r in csv.DictReader(open(p))if int(r['n'])>=65536]
    for h in sorted({k['how'] for k in rows}):
        a=[k for k in rows if k['how']==h]
        print(p,h,len(a))
        print({k:sum(z[k]for z in a)for k in a[0]if k not in ('block','how','peak','maxcut','crc')})
        print('opened maximum',max(r['opened']for r in a),'largest cascade',max(r['peak'] for r in a))
