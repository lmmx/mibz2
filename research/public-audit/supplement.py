"""Look up missing *cited* public blobs only. Cache outside the checkout.

This is a fallback when a shallow clone lacks a dated branch or commit. A web
failure alone does not prove a link dead. A retrieved mutable branch is not
evidence of the original version.
"""
import collections, concurrent.futures, csv, hashlib, sys, re
from pathlib import Path
from urllib.request import urlopen
from urllib.parse import quote
import targets
cache=Path(sys.argv[1])
cache.mkdir(exist_ok=True)
files={}
for row in csv.DictReader((targets.out/'targets.tsv').open(),delimiter='\t'):
    if row['result']!='ref-unavailable':continue
    m,ref,p,a=targets.locator(row['destination'])
    if m=='blob' and p:
        ref=ref.removeprefix('origin/')
        key=ref+'/'+p
        files[key]=ref,p
def one(key):
    ref,p=files[key]
    url='https://raw.githubusercontent.com/lmmx/mibz2/'+quote(key)
    output=cache/hashlib.sha256(key.encode()).hexdigest()
    try:
        if not output.is_file():
            with urlopen(url,timeout=40) as response:
                assert response.status==200
                data=response.read(12*1024**2)
                if len(data)>=12*1024**2:raise ValueError('large response')
            output.write_bytes(data)
        data=output.read_bytes()
        return [key,url,'snapshot' if re.fullmatch(r'[0-9a-f]{40}',ref) else 'short-or-branch',hashlib.sha256(data).hexdigest(),len(data)]
    except Exception as e:
        return [key,url,str(e),'',0]
with concurrent.futures.ThreadPoolExecutor(3) as pool:
    rows=list(pool.map(one,sorted(files)))
with (targets.out/'additional-targets.tsv').open('w') as f:
    w=csv.writer(f,delimiter='\t',lineterminator='\n')
    w.writerow(['target','url','result','sha256','bytes'])
    w.writerows(rows)
print(collections.Counter(r[2] for r in rows))
