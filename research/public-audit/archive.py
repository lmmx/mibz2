"""Census of raw benchmark deposits. Never execute or unpack an attachment.

Optional argument caches only normalised runs in a local scratch directory.
Each arm here has its own wall and CPU clock. No arm-to-arm or release-to-release
comparison is licensed by these aggregates alone.
"""
import csv,hashlib,io,json,math,subprocess,sys,tarfile
from collections import defaultdict,Counter
from statistics import median
from pathlib import Path
A=Path(__file__).resolve().parent
I=A/'inventory'
E='e9c79a00e281b4e285669cf3a2bdac055ed39603'
def main():
    meta={}
    local=Path(sys.argv[1]) if len(sys.argv)>1 else None
    if local:local.mkdir(exist_ok=True)
    batch=subprocess.Popen(['git','cat-file','--batch'],stdin=subprocess.PIPE,stdout=subprocess.PIPE)
    def read(k):
        batch.stdin.write((meta[k]+'\n').encode())
        batch.stdin.flush()
        oid,typ,size=batch.stdout.readline().split()
        assert oid.decode()==meta[k] and typ==b'blob'
        b=batch.stdout.read(int(size))
        assert len(b)==int(size) and batch.stdout.read(1)==b'\n'
        return b
    for l in subprocess.check_output(['git','ls-tree','-r',E]).decode().splitlines():
        record,filename=l.split('\t')
        meta[filename]=record.split()[-1]
    counts=Counter()
    tab=(I/'bundles.tsv').open('w')
    arm=(I/'observations.tsv').open('w')
    w=csv.writer(tab,delimiter='\t',lineterminator='\n').writerow
    v=csv.writer(arm,delimiter='\t',lineterminator='\n').writerow
    w('id bundle git_object sha256 compressed_bytes checksum files run_files rows timed note'.split())
    v('id member corpus threads arm n sizes hash_count median_wall_s median_cpu_s median_api_s median_peak_kib output_gb_per_median_wall'.split())
    def med(rows,k):
        values=[r[k] for r in rows if type(r.get(k)) in (int,float) and r[k]>=0]
        return round(median(values),10) if values and len(values)==len(rows) else ''
    for index,key in enumerate(sorted(x for x in meta if x.endswith('.tar.gz')),1):
        ident=f'B{index:03}'
        data=read(key)
        h=hashlib.sha256(data).hexdigest()
        sig=key+'.sha256'
        result='absent'
        if sig in meta:
            sigtext=read(sig).decode(errors='replace')
            result='matches' if h in sigtext.split() else 'check'
        args=[ident,key,meta[key],h,len(data),result]
        nfile=nlog=nrow=ntime=0
        notes=set()
        counts[result]+=1
        try:
            with tarfile.open(fileobj=io.BytesIO(data),mode='r|gz') as tar:
                for obj in tar:
                    if not obj.isfile():continue
                    nfile+=1
                    if obj.name.split('/')[-1]!='runs.jsonl':continue
                    nlog+=1
                    rows=defaultdict(list)
                    with tar.extractfile(obj) as log:
                        for raw in log:
                            if not raw.strip():continue
                            try:r=json.loads(raw)
                            except (ValueError,UnicodeDecodeError):
                                notes.add('non-JSON row')
                                continue
                            nrow+=1
                            if not isinstance(r,dict) or not all(k in r for k in ('arm','threads','corpus','wall')) or not isinstance(r['wall'],(float,int)) or r['wall']<=0:
                                notes.add('other schema or no positive wall')
                                continue
                            ntime+=1
                            # Remove machine logs and local workspace paths.
                            q={k:r[k] for k in ('arm','threads','corpus','round','wall','cpu','api_s','out','hash','rss_kb','termination','err_kind','sha256','cpus') if k in r}
                            a=q['arm']=str(q['arm']).split('@')[0]+('@base' if '@' in str(q['arm']) else '')
                            rows[str(q['corpus']),str(q['threads']),a].append(q)
                    if rows and local:
                        with (local/(ident+'-'+str(nlog)+'.jsonl')).open('w') as f:
                            for group in rows.values():
                                for q in group:f.write(json.dumps(q)+'\n')
                    for group,items in sorted(rows.items()):
                        sizes=set(t.get('out') for t in items)
                        n=next(iter(sizes))
                        wall=med(items,'wall')
                        rate=round(n/wall/1e9,8) if len(sizes)==1 and type(n)==int and wall else ''
                        hashes=set(t.get('hash') for t in items if t.get('hash'))
                        v([ident,nlog,*group,len(items),n if len(sizes)==1 else 'mixed',len(hashes),wall,med(items,'cpu'),med(items,'api_s'),med(items,'rss_kb'),rate])
        except (tarfile.TarError,ValueError,TypeError,EOFError,OSError) as err:
            notes.add(type(err).__name__)
        w([*args,nfile,nlog,nrow,ntime,', '.join(sorted(notes))])
        counts['files']+=nfile
        counts['with runs.jsonl']+=nlog>0
        counts['rows']+=nrow
        counts['positive wall']+=ntime
        counts['with notes']+=bool(notes)
        if index%50==0:tab.flush();arm.flush()
    batch.stdin.close()
    assert batch.wait()==0
    print(E,index,'tar.gz archives',counts)
    print('Arm suffix @base means an external executable was specified. Distinct external paths can collapse.')
    print('A matching sum authenticates a local read against the adjacent checksum only. Absence of runs.jsonl is not a negative result.')
if __name__=='__main__':main()
