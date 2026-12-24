from collections import Counter,defaultdict
import csv
from price import price,screen

total=defaultdict(Counter)
for f in ['train','test','c00','c07']:
    d=defaultdict(Counter)
    for row in csv.DictReader(open('forest-'+f+'.csv')):
        if row['open']=='0': continue
        a={k:int(v) for k,v in row.items()}
        d[a['round']].update(a)
        if f in ('train','test'):total[a['round']].update(a)
    print(f, 'open',d[0]['open'],'lanes after one, two',d[0]['lanes']/d[0]['n'],d[1]['lanes']/d[0]['n'])
    for i,a in sorted(d.items()):
        print(i,*[a[k] for k in 'open n r q valleys peaks lanes overlays material over16 area16'.split()])
print('Open primary')
c=0
free=0
for i,a in sorted(total.items()):
    print(i,dict(a))
    c+=(a['r']*(price('rand_hop_mlp_open_l2')+0.294)+a['q']*price('elim_step_l2_v6')+
        a['overlays']*price('word_copy_le16')+a['material']*price('put_byte'))/1e6
    free+=a['r']*price('rand_hop_mlp_open_l2')/1e6
    e0=a['lanes']*price('rand_hop_mlp_open_l2')/1e6
    e=e0+((a['lanes']-a['over16'])*price('word_copy_le16')+a['over16']*9.43+
         a['area16']*price('word_copy_chunk32_byte'))/1e6
    screen(a,'free routing + free output',free,e0)
    screen(a,'existing primitives',c,e)
