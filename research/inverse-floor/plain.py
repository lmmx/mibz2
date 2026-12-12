import csv,sys
from statistics import median
c={}
for x in csv.DictReader(open(sys.argv[1]),delimiter='\t'):
    h,m,r=[int(x[k]) for k in ('h','mode','round')]
    assert int(x['bytes'])==209700196 and int(x['blocks'])==431
    assert int(x['fold'])*4%(2**64)==2207528678264994632
    assert int(x['ordered'])==((20394397 if h==8 else 26571866) if m else 0)
    assert (h,m,r) not in c
    c[h,m,r]={k:float(x[k]) for k in ('ms','scan','front','open','order','trim','produce','finish','crc_fold')}
arm=['Open','T','16','16skip','32','32skip','mixed']
print('h name wall min max scan front construct order produce finish crc_fold paired_wall/T paired_produce/T paired_wall/Open')
for h in (8,16):
    for i,name in enumerate(arm):
        def column(k):return [c[h,i,j][k] for j in range(1,8)]
        def ratios(k,m):return [z/c[h,m,j][k] for j,z in enumerate(column(k),1)]
        print(h,name,*[round(y,4) for y in (median(column('ms')),min(column('ms')),max(column('ms')),*[median(column(k)) for k in ('scan','front','open','order','produce','finish','crc_fold')],median(ratios('ms',1)),median(ratios('produce',1)),median(ratios('ms',0)))])
