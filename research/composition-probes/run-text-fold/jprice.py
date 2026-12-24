import csv
from collections import Counter,defaultdict
from statistics import median
from price import screen
from iprice import summary,costs

def ingest(groups):
    c=defaultdict(Counter)
    timings=defaultdict(Counter)
    for g in groups:
        for row in csv.DictReader(open('movcounts-'+g+'.csv')):
            a={k:int(v) for k,v in row.items()}
            key=a['cut']
            for x in ('maxspan','max'):
                c[key][x]=max(c[key][x],a.pop(x))
            c[key].update(a)
        for row in csv.DictReader(open('I2/'+g+'.csv')):
            timings[row['arm']][int(row['rep'])]+=int(row['ns'])
    z=median(timings['index'].values())
    pub=median(timings['publish'][k]-timings['trace'][k] for k in range(5))
    exp=costs(128,summary(groups)[128,8])[4]
    return c,z,pub,exp

def estimates(c,z,pub,e):
    count=c['records']
    hints=count*1.33
    copies=.095*c['h']
    all_ops=c['raw']+c['wide']+c['rays']+c['seedpref']
    init=(z+pub)/4
    fast=init+copies+hints+.86*count+all_ops*1.33+(c['advance']+c['start'])*.294
    return [v/1e6 for v in (init,fast,fast+(c['advance']+c['start'])*(1.33-.294),fast+all_ops*(4.45-1.33),fast+count*(7.4-.86),fast+c['wide']*5.55,fast+e*1e6)]

def report(groups):
    counts,z,pub,e=ingest(groups)
    print(groups,'index,publication ms',z/1e6,pub/1e6,'E',round(e,2))
    print('cut rec pos used raw wide advance fast gt1 max maxpossible clipped / Cbase cheap scan L3 merge put cheap+E')
    for cut,c in counts.items():
        a=estimates(c,z,pub,e)
        print(cut,*[c[x] for x in ('records','positive','used','raw','wide','advance','fast','big','max','maxspan','clipped')],*[round(i,2) for i in a])
        if len(groups)>1:
            screen(c,'move cheap',a[1],e)
            screen(c,'move @ L3',a[3],e)
            print('VM residual ms',round((156.375-e-a[0])*4,2),'per movement ns including new setup',round((156.375-e-a[0])*4e6/(c['raw']+c['wide']+c['rays']),2))
if __name__=='__main__':
    for g in ['train','test','c00','c07']:report([g])
    report(['train','test'])
