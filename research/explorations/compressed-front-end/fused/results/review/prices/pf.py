import subprocess,resource,statistics,sys
B='/home/user/mibz2/target/cfe-fused/mem/jb/bin/'
for f in ('/home/user/mibz2/corpora/wikidata.bz2',):
    for w in ('1','10'):
        for a in ('stock','final'):
            v=[]
            for _ in range(3):
                b=resource.getrusage(resource.RUSAGE_CHILDREN).ru_minflt
                p=subprocess.run(['nice',B+a,'once',w,f],capture_output=True,text=True)
                v.append(resource.getrusage(resource.RUSAGE_CHILDREN).ru_minflt-b)
            print(f.split('/')[-1],w,a,v,p.stdout.strip()[:150],p.stderr[:100])
