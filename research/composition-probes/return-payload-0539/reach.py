import csv,sys,collections
rows=list(csv.DictReader(open(sys.argv[1])))
print('group predicate hits visits pct one_pct long_pct output_pct')
for k in [2,4,8,16,32,64]:
    for kind in ('whole','aligned','payload','unaligned','neighbor','parallel'):
        s=[r for r in rows if int(r['k'])==k and r['kind']==kind]
        assert len(s)==117
        def t(j):return sum(int(r[j]) for r in s)
        assert t('m')==13580276 and t('long')==866245
        print(k,kind,t('hits'),k*t('hits'),*[f'{100*x:.4f}' for x in (k*t('hits')/t('m'),t('one')/10974632,t('long_saved')/t('long'),t('bytes')/t('n'))])
