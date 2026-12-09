import subprocess, sys, re
def parse(path):
    out=subprocess.run(['callgrind_annotate','--inclusive=yes','--threshold=100',path],capture_output=True,text=True).stdout
    res={}
    for line in out.splitlines():
        if line.startswith('Events shown:'):
            names=line.split(':',1)[1].split()
        if 'pool_live_set' not in line and 'pooled.rs' not in line: continue
        m=re.search(r'mibz2::pooled::(probe_decode|probe_read|probe_fold)\b',line)
        if not m: continue
        head=re.split(r'\s(?=[/a-zA-Z<])', line.strip(), maxsplit=1)[0]
        head=re.sub(r'\([^)]*\)','',head)
        try:
            nums=[0 if t=='.' else int(t.replace(',','')) for t in head.split()]
        except ValueError:
            continue
        if len(nums)!=len(names): continue
        d=dict(zip(names,nums))
        if m.group(1) not in res or d['Ir']>res[m.group(1)]['Ir']: res[m.group(1)]=d
    return res
print('arm\tphase\tIr\tLL miss lines\tLL dirty write-backs\tmodel DRAM MB per copy')
for tag in sys.argv[1:]:
    r=parse('/tmp/cg20.'+tag); tot=0
    for ph in ['probe_read','probe_decode','probe_fold']:
        d=r.get(ph,{})
        mi=d.get('ILmr',0)+d.get('DLmr',0)+d.get('DLmw',0); wb=d.get('ILdmr',0)+d.get('DLdmr',0)+d.get('DLdmw',0)
        mb=(mi+wb)*64/1e6; tot+=mb
        print(f"{tag}\t{ph[6:]}\t{d.get('Ir',0)}\t{mi}\t{wb}\t{mb:.1f}")
    print(f"{tag}\tall\t\t\t\t{tot:.1f}")
