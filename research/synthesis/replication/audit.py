import csv,sys,subprocess,pathlib
w,data=map(pathlib.Path,sys.argv[1:3])
arm=sys.argv[3] if len(sys.argv)>3 else 'audit'
r=subprocess.run([w/arm,data/'wiki.bz2','verify',w/'check'],check=True,capture_output=True)
assert (w/'check').read_bytes()==subprocess.check_output(['bzip2','-dc',str(data/'wiki.bz2')])
admit=[]
rows=[]
for line in r.stderr.splitlines():
    k,*v=line.split()
    assert k in (b'tour',b'admit',b'seams')
    if k==b'tour': rows.append(list(map(int,v)))
    if k==b'admit': admit.append(int(v[0]))
want=[int(x['n']) for x in csv.DictReader(open('../diagonal/projection.csv')) if int(x['n'])>=65536]
assert sorted(admit)==sorted(want) and len(rows)==233
print(len(rows),list(map(sum,zip(*rows))),list(map(max,zip(*rows))),file=sys.stderr)
out=csv.writer(sys.stdout,lineterminator='\n')
out.writerow(['n','retained','advances','dynamicCapacityBytes'])
out.writerows(sorted(rows))
