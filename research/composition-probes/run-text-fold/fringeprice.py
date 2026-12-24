from collections import Counter,defaultdict
from statistics import median
from price import screen
import csv

def rows(file):
    for r in csv.DictReader(open(file)):
        yield {k:int(v) for k,v in r.items()}

def aggregate(groups):
    collect=defaultdict(Counter)
    for g in groups:
        words={(a['id'],a['t']):a for a in rows('multi-'+g+'.csv') if a['b']==128}
        relaxed={(a['id'],a['t']):a for a in rows('subset-'+g+'.csv') if a['merge']==0 and a['skip']==1}
        for a in rows('fringe-'+g+'.csv'):
            z=words[a['id'],a['t']]
            for k,l in [('n','n'),('r','r'),('m','m'),('k','kt'),('eq','rays'),('live','active'),('flat','h')]+([('area','area'),('seed','seed'),('deep','long')] if a['psi'] else []):
                assert a[k]==z[l],(g,a,z,k,l)
            if a['psi'] and a['t']<64:
                a['actions']=relaxed[a['id'],a['t']]['actions']
                assert a['actions']<=a['steps']
            assert a['push']-a['miss']==a['leaves']-1==a['resume']
            assert a['tape']==a['steps']+a['shared']
            a['split']=int(a['seed']>0)
            a['blocks']=1
            c=collect[a['psi'],a['t']]
            for k in ('top','sharp'): c[k]=max(c[k],a.pop(k))
            c.update(a)
    return collect

def prices(c):
    base=.86*c['r']+.294*c['m']
    probes=c['steps']+c['leaves']+c['seed']+c['blocks']
    cheap=base+1.33*probes+.095*c['tape']
    consume=1.85*c['m']+.52*c['split']+(9.43-.52)*c['deep']+.017*c['area']
    cost=cheap+consume
    untrim=cost+1.33*c['push']
    sharp=cost+(1.33+5.2)*c['resume']
    return [v/1e6 for v in (cheap,consume,cost,untrim,sharp,untrim+3.12*probes,untrim+3.12*c['m'],untrim+3.12*(probes+c['m']))]
def observed():
    values=Counter()
    for folder in ('I2','J2'):
        d=defaultdict(Counter)
        for g in ('train','test'):
            for a in csv.DictReader(open(folder+'/'+g+'.csv')):
                d[a['arm']][int(a['rep'])]+=int(a['ns'])
        for name,w in d.items():values[folder+name]=median(w.values())/1e6
        before='trace' if folder=='I2' else 'recover'
        values[folder+'pub-only']=median(d['publish'][k]-d[before][k] for k in range(5))/1e6
    return values
def report(groups):
    t=aggregate(groups)
    print(groups)
    print('psi T / steps relaxed push miss leaves cross+ eq tape flat in M / stack sharp / C E CE raw trimmed C_L3 E_L3 both')
    for k,a in sorted(t.items(),reverse=True):
        print(*k,*[round(a[q]/1e6,3) for q in ('steps','actions','push','miss','leaves','nonempty','eq','tape','flat')],a['top'],a['sharp'],*[round(x,2) for x in prices(a)])
    if len(groups)>1:
        obs=observed()
        print(dict(obs))
        # Sensitivity, using T8 I2 or J2 as a fixed comparison across shapes.
        for k in ((1,4),(1,8),(1,16),(1,32),(1,64)):
            c=t[k]
            z=prices(c);e=z[1]
            hits=(c['steps']+c['leaves']+c['seed']+c['blocks'])/1e6
            total=4*(156.375-e)
            print(k,'max VM C',round(total,2),'break even ns per visit including all residual work after T8 setup + publication')
            for tag,b in (('I2',obs['I2base']+obs['I2pub-only']),('J2',obs['J2wire']+obs['J2pub-only'])):
                print(tag,round(b,3),round((total-b)/hits,2))
            screen(c,f'{k} untrimmed',z[3]-e,e)
            screen(c,f'{k} L3 trajectories',z[5]-e,e)
if __name__=='__main__':
    for g in ['train','test','c00','c07']:report([g])
    report(['train','test'])
