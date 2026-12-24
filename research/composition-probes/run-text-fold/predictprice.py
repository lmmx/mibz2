import csv,sys
from price import screen
from collections import Counter,defaultdict


def aggregate(groups,partial=False):
    raw=defaultdict(Counter)
    for g in groups:
        counts=Counter()
        for row in csv.DictReader(open('predict-'+g+'.csv')):
            if partial and None in row.values():break
            a={k:int(v)for k,v in row.items()}
            key=(a.pop('freq'),a.pop('k'))
            assert a['cut0']+a['cut']==a['m']
            assert a['book']<=a['n']-a['m']
            assert a['active']<=a['states']<=a['groups']<=a['contacts']
            counts[key]+=1
            raw[key].update(a)
        if not partial:assert len(counts)==60 and len(set(counts.values()))==1
    return raw


def model(a):
    b=a['states'];m=a['m']
    C=.86*a['r']+.294*m+.095*a['book']+1.33*b
    E=(1.33+.52)*m+(9.43-.52)*a['long']+.017*a['deep']
    free=(.86*a['r']+(1.33+.52+.294)*a['cut0']+1.33*b+(9.43-.52)*max(0,a['long']-a['cut'])+.017*a['deep'])
    T=C+E
    return [q/1e6 for q in [C,E,T,free,T+.294*a['precontacts'],T+1.33*a['pregroups'],T+3.17*b,T+3.12*(b+m),T+7.4*a['gaps'],T+7.4*(a['gaps']+a['goodruns'])]]


def report(groups):
    raw=aggregate(groups)
    rank=sorted(raw,key=lambda k:model(raw[k])[2])
    keys='states precontacts pregroups active cut0 cut m goodruns gaps errruns book positive origins long deep'.split()
    print(groups,'in millions')
    print('B k',*keys,'| C E CE freeCycle priorRuns priorGroups v6 L3 gaps allBreaks')
    for k in rank:
        a=raw[k]
        print(*k,*[round(a[j]/1e6,3) for j in keys],'|',*[round(x,2) for x in model(a)])
    for j in [2,3,4,5,6,7,8,9]:
        k=min(raw,key=lambda z:model(raw[z])[j])
        print('min',j,k,round(model(raw[k])[j],3))
    return rank


if __name__=='__main__':
    if len(sys.argv)>1:report(sys.argv[1:])
    else:
        for g in ['train','test','c00','c07']:
            r=report([g])
            if g=='train':selector=r[0]
        report(['train','test'])
        a=aggregate(['train','test'])[selector]
        print('locked',selector,dict(a))
        all_data=aggregate(['train','test'])
        print('minimum with .86/scan contact + 1.33/per nonempty class incidence', min((round(model(z)[2]+(.86*z['precontacts']+1.33*z['pregroups'])/1e6,3),k) for k,z in all_data.items()))
        c,e,t,*_=model(a)
        screen(a,'O1 free classifier',c,e)
        screen(a,'O1 repeated scan',c+.294*a['precontacts']/1e6,e)
        screen(a,'O1 state discovery',c+1.33*a['pregroups']/1e6,e)
        print('ns per classification contact',round((156.375-t)*1e6/a['precontacts'],4),'or group',round((156.375-t)*1e6/a['pregroups'],4))
