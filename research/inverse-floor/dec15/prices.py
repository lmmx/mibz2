import statistics,sys,math
for path in sys.argv[1:]:
 rows=[line.split() for line in open(path) if len(line.split())==6 and line.split()[2].isdigit()]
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
   h={5:2.776,6:2.571,8:2.365,10:2.262,12:2.201,16:2.131,20:2.093,24:2.069,30:2.045,32:2.040,36:2.030,40:2.023}.get(len(xs),float('nan'))*statistics.stdev(xs)/len(xs)**0.5
   print('vs',base,' '.join(str(round(math.exp(v),4)) for v in [m,m-h,m+h]),end=' ')
  print()
