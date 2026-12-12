from pathlib import Path
import csv,sys
rows=[]
for line in Path(sys.argv[1]).read_text().splitlines():
    tag,*nums=line.split()
    assert tag=='reverse'
    rows.append(list(map(int,nums)))
want=[int(x['n']) for x in csv.DictReader(open('../diagonal/projection.csv')) if int(x['n'])>=65536]
assert sorted(x[0] for x in rows)==sorted(want) and len(rows)==233
print(len(rows),list(map(sum,zip(*rows))),list(map(max,zip(*rows))),file=sys.stderr)
out=csv.writer(sys.stdout,lineterminator='\n')
out.writerow(['n','retained','thick','bands','tapeLength','tapeCapacity','advances'])
out.writerows(sorted(rows))
