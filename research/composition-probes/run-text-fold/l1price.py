from statistics import median
from collections import Counter,defaultdict
import csv
from subprice import aggregate,price
from price import screen
def compare(groups):
    t=aggregate(groups)
    clock=defaultdict(Counter)
    caps=Counter()
    for g in groups:
        for a in csv.DictReader(open('L1/'+g+'.csv')):
            clock[a['arm']][int(a['rep'])]+=int(a['ns'])
        for a in csv.DictReader(open('L1/counts-'+g+'.csv')):
            q=int(a['t'])
            caps[q]=max(caps[q],int(a['space']))
    print(groups)
    for k in [(8,0,1),(16,1,1)]:
        a=t[k]
        e=price(a)[1]
        b,f,d=[median(clock[x+str(k[0])].values())/1e6 for x in ('base','trace','direct')]
        print(k,caps[k[0]],'base trace direct E quarter+C full freq+C',*[round(x,3) for x in (b,f,d,e,d/4+e,d*2.30/4.881+e)])
        if len(groups)>1:
            screen(a,'VM quarter '+str(k),d/4,e)
            room=4*(156.375-e)
            print('room',room,'required transfer',round((156.375-e)/d,4),'excess',round(d-room,2))
            if k[1]:
                print('ns to save per masked transfer',round((d-room)*1e6/a['masked'],2),'even free trace',round((b+d-f)/4+e,2))
if __name__=='__main__':
    for g in ('train','test','c00','c07'): compare([g])
    compare(['train','test'])
