import subprocess,random,json,sys
arms=sys.argv[1].split(','); n=int(sys.argv[2]); out=sys.argv[3]; f=sys.argv[4]
random.seed(42)
with open(out,'w') as o:
    for r in range(n):
        a=arms[:]; random.shuffle(a)
        for x in a:
            l=subprocess.run(['taskset','-c','1','/tmp/lay/'+x,'child','mibz2','1',f],capture_output=True,text=True).stdout.strip().splitlines()[-1]
            d=json.loads(l) if l.startswith('{') else {'raw':l}
            d.update(round=r,arm=x); o.write(json.dumps(d)+'\n')
