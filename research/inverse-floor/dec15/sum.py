import csv,sys
for file in sys.argv[1:]:
 rows=[{k:int(v) for k,v in row.items()} for row in csv.DictReader(open(file),delimiter='\t')]
 print(file,len(rows))
 for k in rows[0]:
  v=[row[k] for row in rows]
  print(k,sum(v),max(v),sum(bool(x) for x in v))
