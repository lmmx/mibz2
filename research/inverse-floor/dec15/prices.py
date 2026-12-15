import statistics,sys,math
for path in sys.argv[1:]:
 rows=[line.split() for line in open(path) if line[0].isdigit()]
 arms={x[0] for x in rows}
 width=len(arms)
 assert len(rows)%width==0
 rounds=[]
 for i in range(0,len(rows),width):
  batch={r[0]:int(r[2])/1e6 for r in rows[i:i+width]}
  assert set(batch)==arms
  rounds.append(batch)
 print(path, len(rounds))
 for arm in sorted(arms):
  print(arm, round(statistics.median(x[arm] for x in rounds),4),end=' ')
  for base in sorted(arms):
   if base==arm:continue
   xs=[math.log(x[arm]/x[base]) for x in rounds]
   m=statistics.mean(xs)
   h=2.201*statistics.stdev(xs)/len(xs)**0.5 if len(xs)==12 else 0
   print('vs',base,' '.join(str(round(math.exp(v),4)) for v in [m,m-h,m+h]),end=' ')
  print()
