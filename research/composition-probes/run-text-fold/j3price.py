"""J3 model sensitivities from the built programme and exported clocks."""
from iprice import summary,costs
from price import screen
from collections import Counter
from statistics import median
import csv

def load(groups):
    times=Counter()
    z=Counter()
    for group in groups:
        for row in csv.DictReader(open('J2/'+group+'.csv')):
            if row['arm']=='publish':
                times[int(row['rep'])]+=int(row['ns'])
        for row in csv.DictReader(open('J2/counts-'+group+'.csv')):
            m=int(row['m'])
            z['lines']+=(m+7)//8
            z['outside']+=max(0,(m+7)//8-4096)
            z['m']+=m
            z['n']+=int(row['n'])
            z['capacity']=max(z['capacity'],int(row['capacity']))
    return median(times.values())/1e6,z
if __name__=='__main__':
    for g in [['train'],['test'],['c00'],['c07'],['train','test']]:
        t,z=load(g)
        c=summary(g)[128,8]
        assert z['m']==c['m']
        E=costs(128,c)[4]
        print(g,'C',round(t,3),'E model',round(E,3),dict(z))
    room=156.375-t/4-E
    print('room x1',room,'fraction replacing L2 visits',room*1e6/(c['m']*(4.45-1.33)))
    for rate in [4,4.881/2.30]:
        screen(c,f'{rate:.2f}x all L2',t/rate,E)
        screen(c,f'{rate:.2f}x compulsory',t/rate,E+z['outside']*(4.45-1.33)/1e6)
        screen(c,f'{rate:.2f}x all L3',t/rate,E+c['m']*(4.45-1.33)/1e6)
