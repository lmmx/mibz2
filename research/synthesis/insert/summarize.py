import csv,sys
for f in sys.argv[1:]or ['add.csv']:
    rows=[{k:int(v)for k,v in x.items()}for x in csv.DictReader(open(f))if int(x['n'])>=500000]
    for (t,m) in sorted({(a['tag'],a['method'])for a in rows}):
        z=[a for a in rows if a['tag']==t and a['method']==m]
        for a in z:
            assert a['price']+a['r']==a['steps']
            assert a['D']+1-a['r']==a['bands']
            assert a['price']+a['twice']==a['extended']
            assert a['steps']+a['bands']==1+a['cuts']
        print(t,m,len(z),{k:sum(x[k]for x in z)for k in z[0]if k not in ('block','tag','method','top','widest','n','out','crc')})
        print('peaks',max(x['widest']for x in z),max(x['top']for x in z))
