import csv,sys
for f in sys.argv[1:]or['run.csv']:
    a=[{k:int(v)for k,v in r.items()}for r in csv.DictReader(open(f))if int(r['n'])>=500000]
    ref={int(z['block']):z for z in csv.DictReader(open('../diagonal/audit.csv'))}
    print(f)
    for cut,b in sorted({(x['cut'],x['bits'])for x in a},reverse=True):
        z=[x for x in a if x['cut']==cut and x['bits']==b]
        if cut==16:
            print('native mismatches',sum(int(ref[x['block']]['bands'])!=x['bands']for x in z))
        print(cut,b,len(z),{k:sum(x[k] for x in z)for k in z[0]if k not in ('cut','bits','crc','block','width','far','longest','peak')})
        print('max',*[max(x[k]for x in z)for k in ('peak','width','far','longest')])
        for r in z:assert r['split']+r['abc']==r['steps']+r['bands']
