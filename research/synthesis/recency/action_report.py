import csv,collections
d=collections.defaultdict(collections.Counter)
for x in csv.DictReader(open('action.csv')):
    if x.get('crc') and int(x['n'])>=500000:
        v=d[int(x['k'])]
        for w in 'packets uses hot cold shift spills with_thin stores pages runs'.split():v[w]+=int(x[w])
        v['blocks']+=1
for k,v in sorted(d.items()):print(k,round(v['uses']/v['runs'],4),dict(v))
