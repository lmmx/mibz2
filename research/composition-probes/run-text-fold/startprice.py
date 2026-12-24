from collections import Counter,defaultdict
import csv
from statistics import median
from pathlib import Path
from price import screen
from fringeprice import rows

def calc(groups):
    c=Counter()
    times=defaultdict(Counter)
    for g in groups:
        pp=[r for r in rows('M1/counts-'+g+'.csv') if r['t']==16]
        for z,r in zip(rows('starts-'+g+'.csv'),pp,strict=True):
            assert all(z[k]==r[k] for k in ('id','n','raw','codes'))
            assert z['legal']
            c.update(z)
            c['blocks']+=1
            for k in ['m','long','area','visits','eq']:c[k]+=r[k]
        for folder in ['M1','M2']:
            if not Path(folder+'/'+g+'.csv').exists():continue
            for a in csv.DictReader(open(folder+'/'+g+'.csv')):
                times[folder+a['arm']][int(a['rep'])]+=int(a['ns'])
    med={k:median(v.values())/1e6 for k,v in times.items()}
    e=1.33*c['visits']+.52*(c['visits']+c['blocks'])+(9.43-.52)*c['long']+.017*c['area']
    compulsory=c['cold']*3.12
    word=c['positive']*1.33
    charged=e+compulsory+word
    return c,med,[x/1e6 for x in (e,word,compulsory,charged)]
def report(groups):
    c,med,emit=calc(groups)
    b=med['M1book16']
    print(groups,dict(c))
    print('book',round(b,3),'logical MB written',round(64*c['stamps']/1e6,3),'E code cold total',*[round(x,3)for x in emit])
    if len(groups)==2:
        for q in [.86,1.33,4.45,7.4,64*.006]:
            screen(c,f'stamp {q}',b/4+q*c['stamps']/1e6,emit[-1])
        print('room VM',round(4*(156.375-emit[-1]),2),'ns/start',round((4*(156.375-emit[-1])-b)*1e6/c['stamps'],3))
    if 'M2starts' in med:
        print('observed',*[f'{k} {v:.2f}' for k,v in med.items() if k.startswith('M2')])
        if len(groups)==2:
            m=med['M2starts']
            screen(c,'quarter min',m/4,emit[0])
            screen(c,'quarter + code + cold',m/4,emit[-1])
            screen(c,'frequency + code + cold',m*2.30/4.881,emit[-1])
if __name__=='__main__':
    for g in ['train','test','c00','c07']:report([g])
    report(['train','test'])
