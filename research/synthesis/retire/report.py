import csv
import subprocess
rows=list(csv.DictReader(open('actual.csv')))
for w in (16,32,64):
    path='4caaf42a6:research/composition-probes/donor-retirement/slots%d.tsv'%w
    base=list(csv.DictReader(subprocess.check_output(['git','show',path],text=True).splitlines(),delimiter='\t'))
    y=[{k:int(v) for k,v in r.items()} for r in rows if int(r['W'])==w]
    assert len(y)==len(base)==431
    for r,b in zip(y,base):
        for i,j in [('block','block'),('n','n'),('calls','copies'),('pieces','pieces'),('debits','debits'),('credits','credits'),('peak','peak_lines'),('area','line_area'),('baseline','retain_area')]:
            assert r[i]==int(b[j]),(i,r,b)
    def sm(k):return sum(r[k] for r in y)
    print(w,'431 matched')
    for k in list(y[0])[2:]:
        print(k,sm(k),max(r[k] for r in y))
    print('prior counter updates',sm('credits')+sm('debits'))
    print("tile saves and sealed decrements",sm("saves")+sm("visits")-sm("open_debits"))
    print('calls + positive starts + saves + last visits',sm('calls')+sm('positive')+sm('saves')+sm('visits'))
    print('over 256 KiB',sum(r['space']>262144 for r in y))
