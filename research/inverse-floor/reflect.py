from service_model import jobs
from collections import Counter
from tolls import read
q=read('reflect')
assert len(q)==431*26
ref={(a['i'],a['r']):a for a in read('incumbent') if a['d']==40}
for t in [0,1]:
    for r in range(13):
        s=Counter()
        for i in range(431):
            a=q[26*i+13*t+r]
            assert (i,t,r)==(a['i'],a['pair'],a['r'])
            assert 4*a['k']+8*a['m1']+24*a['m2']==a['work']>=a['target']
            if r:assert a['work']<=q[26*i+13*t+r-1]['target']
            else:assert a['work']==ref[i,0]['work']
            s.update(a)
        print(t,r,*(s[k] for k in ['k','m1','m2','changes','work','target']),round(s['work']*4/49050000,6),4114314000-s['work']*4)
    jobs(q[13*t+12::26],t)
