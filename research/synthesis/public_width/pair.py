import csv,random,statistics as st,sys
from pathlib import Path
from compare import execute,head,extra
def pair():
    rows=['tour','broad','reverse']
    with open('two.csv','w') as f:
        w=csv.writer(f,lineterminator='\n')
        w.writerow(head+extra)
        for arm in rows:
            r,_=execute(arm,'w3',verify=True)
            z,c=execute(arm,'w3',True,True)
            assert r[5:11]==z[5:11]
            if arm!='tour':assert c['actual']==932
            else:assert c['tour']==932
            w.writerow(r+[c[k]for k in extra]);f.flush()
    with open('direction.csv','w') as f:
        w=csv.writer(f,lineterminator='\n')
        w.writerow(['round','pos']+head)
        import itertools
        orders=list(itertools.permutations(rows))
        random.Random(57883).shuffle(orders)
        for i,g in enumerate(orders,1):
            for j,b in enumerate(g):
                r,_=execute(b,'w3');w.writerow([i,j]+r);f.flush()
            print('directions',i,flush=True)
if __name__=='__main__':pair()
