import csv,sys,subprocess,pathlib
w,data=map(pathlib.Path,sys.argv[1:3])
r=subprocess.run([w/'study',data/'wiki.bz2','verify',w/'check'],capture_output=True)
if r.returncode:
    print(r.stdout[-500:],r.stderr[-1024:],file=sys.stderr)
    r.check_returncode()
assert (w/'check').read_bytes()==subprocess.check_output(['bzip2','-dc',str(data/'wiki.bz2')])
rows=[]
for line in r.stderr.splitlines():
    k,*v=line.split()
    assert k==b'book'
    rows.append(list(map(int,v)))
want=[int(x['n']) for x in csv.DictReader(open('../diagonal/projection.csv')) if int(x['n'])>=65536]
large=[row for row in rows if row[0]>=65536]
print(len(rows),len(large),list(map(sum,zip(*large))),list(map(max,zip(*large))),file=sys.stderr)
assert sorted(x[0] for x in large)==sorted(want)
out=csv.writer(sys.stdout,lineterminator='\n')
out.writerow('n declarations roots forced visits literalRoots fresh innerHits copied rootHits shortHits longHits largest deepest advances segmentCapacity declarationCapacity rootCapacity stackCapacity'.split())
out.writerows(sorted(rows))
