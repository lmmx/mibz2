"""M3 paid lengths and cumulative time. Baselines and transfers in price.py."""
import csv
from collections import defaultdict,Counter
from statistics import median
from price import screen
from fringeprice import rows


def report(groups):
    c=Counter()
    times=defaultdict(Counter)
    peak=Counter()
    for g in groups:
        for z,r in zip(rows('M3/counts-'+g+'.csv'),rows('starts-'+g+'.csv'),strict=True):
            assert z['id']==r['id'] and z['n']==r['n'] and z['m']+3840==r['slots']
            assert z['positive']==r['full'] and z['m']<=z['batches']*64
            assert z['batches']<=z['m']//16+32
            c.update({k:v for k,v in z.items() if k not in ('bytes','reader','output','id')})
            for key in ['bytes','reader','output']:peak[key]=max(peak[key],z[key])
            peak['combined']=max(peak['combined'],sum(z[k] for k in ('bytes','reader','output')))
            c['blocks']+=1
            c['cold']+=r['cold']
        for a in csv.DictReader(open('M3/'+g+'.csv')):
            times[a['arm']][int(a['rep'])]+=int(a['ns'])
    med={k:median(v.values())/1e6 for k,v in times.items()}
    m=c['m']
    q=c['batches']*64
    cuts=c['blocks']*32
    short=(m+c['blocks']-c['long'])*.52
    long=9.43*c['long']+.017*c['deep']
    cold=3.12*c['cold']
    # Conservative for absorbed slots. Also expose nominal read/write traffic.
    t=4*q+12*cuts+2*q+2*m+12*c['positive']+c['n']-m+c['over']+c['seed']-c['blocks']
    o=c['n']+c['seed']+c['over']
    clear=c['n']+c['seed']+16*c['blocks']
    e=(1.33*(q+c['positive'])+cold+long+short)/1e6
    extra=(.006*(2*(q+m)+2*c['over']+clear)+cuts*(5.20+3*1.33))/1e6
    print(groups,dict(c),'peak',dict(peak))
    print('command loads, padded fraction',q,round(q/m-1,4),'cuts',cuts,'traffic MB command+text, writing, zero',*[round(x/1e6,3) for x in (t,o,clear)])
    print('machine C / cumulative walk / full; E query+cold+copy / extra sensitivity',*[round(v,3) for v in [med['starts'],med['walk'],med['complete'],e,extra]])
    print('paired medians ratio to Open',round(median(times['complete'][i]/times['open'][i] for i in range(5)),4))
    if len(groups)==2:
        screen(c,'quarter C + projected E',med['starts']/4,e+extra)
        for mode,f in [('quarter',.25),('freq',2.3/4.881)]:
            screen(c,'all VM '+mode,med['starts']*f,(med['complete']-med['starts'])*f)
        print('required transfer, measured reader vs VM Open remaining',round(med['complete']/156.375,3),round(med['complete']-med['starts'],3),round(med['open']-med['starts'],3))


if __name__=='__main__':
    for g in ['train','test','c00','c07']:report([g])
    report(['train','test'])
