"""Print diagnostic stage costs. Total includes instrumentation and nesting."""
from collections import defaultdict
import csv,statistics,sys
rows=defaultdict(list)
for r in csv.DictReader(open(sys.argv[1])):
    if int(r["round"])>0 or r["mode"]=="micro":
        rows[r['mode'],r['stage']].append(r)
print('mode stage n wall_ms user_ms sys_ms minor major (means)')
for key,rs in rows.items():
    print(*key,len(rs),*[round(statistics.mean(int(r[k]) for r in rs)/scale,4) for k,scale in zip(('ns','user_us','sys_us','minor','major'),[1e6,1e3,1e3,1,1])])
