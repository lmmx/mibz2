import csv,sys,statistics as s
data={}
for x in csv.DictReader(open(sys.argv[1]),delimiter='\t'):
 data.setdefault((int(x['h']),int(x['mode'])),{})[int(x['round'])]={k:float(v) for k,v in x.items()}
ns='ms scan front open order trim produce finish crc_fold'.split()
print('h mode',' '.join(ns),'vs_open vs_open16')
for (h,m),a in sorted(data.items()):
 print(h,m,*[round(s.median(x[k] for x in a.values()),2) for k in ns],*[round(s.median(x['ms']/data[p,0][r]['ms'] for r,x in a.items()),4)for p in [h,16]])
