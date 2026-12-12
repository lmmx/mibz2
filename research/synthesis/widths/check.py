import csv,sys,subprocess,pathlib
w,data=map(pathlib.Path,sys.argv[1:3])
want=[int(x['n']) for x in csv.DictReader(open('../diagonal/projection.csv')) if int(x['n'])>=65536]
headers='n atoms steps products increments ties additions moved left right single sealedBytes sealedRoots allocated failed'.split()
for arm in sys.argv[3:]:
    r=subprocess.run([w/arm,data/'wiki.bz2','verify',w/'check'],capture_output=True)
    if r.returncode:
        print(r.stdout[-400:],r.stderr[-1000:],file=sys.stderr)
        r.check_returncode()
    assert (w/'check').read_bytes()==(w/'gold').read_bytes()
    rows=[]
    seen=[]
    for line in r.stderr.splitlines():
        k,*v=line.split()
        if k==b'width':rows.append(list(map(int,v)))
        elif k==b'tour':seen.append(int(v[0]))
        else:assert False,(k,v)
    print(arm,len(rows),len(seen))
    for k,x in zip(headers,zip(*rows)):print(k,sum(x),max(x))
    assert sorted(x[0] for x in rows)==sorted(want)==sorted(seen)
    assert all(len(r)==len(headers) for r in rows)
    out=csv.writer(open(arm+'.csv','w'),lineterminator='\n')
    out.writerow(headers)
    out.writerows(sorted(rows))
