"""Two independent readers, with positional audit on block contents."""
import bz2,csv,hashlib,pathlib,subprocess,sys
import numpy as np
P=pathlib.Path
root=P('../../target/floor')
src=P('../../corpora/wikidata.bz2').read_bytes()
def sha(x):
    return hashlib.sha256(x).hexdigest()
assert sha(src)=='82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915'
def strict(buf):
    o=bytearray()
    count=0
    while buf:
        d=bz2.BZ2Decompressor()
        assert buf.startswith(b'BZh9')
        o.extend(d.decompress(buf));count+=1
        assert d.eof and len(d.unused_data)<len(buf)
        buf=d.unused_data
    assert len(o)==209700196
    print('libbz2',count,'complete streams',len(o),'bytes',sha(o))
    return np.frombuffer(o,np.uint8)
def read(name):
    with open(name) as f:
        return list(csv.DictReader(f,delimiter='\t'))
def bitdiff(a,b):
    return np.flatnonzero(np.unpackbits(np.bitwise_xor(np.frombuffer(a,np.uint8),np.frombuffer(b,np.uint8))))
name=sys.argv[1]
dst=root/(name+'.bz2')
alt=dst.read_bytes()
assert len(alt)==len(src)
print('altered file bytes',len(alt),'sha256',sha(alt))
a=strict(src);b=strict(alt)
bits=bitdiff(src,alt)
blocks=[{k:int(v) for k,v in t.items()} for t in read('exchanges.tsv') if t['cut']=='0']
test={int(t['block']):{k:int(v) for k,v in t.items() if k!='selections'} for t in read(name+'.tsv')}
start=total=changed=seen=0
for i,s in enumerate(blocks):
    assert s['block']==i
    n=s['bytes']
    delta=np.flatnonzero(a[start:start+n]!=b[start:start+n])
    start+=n
    var=bits[(bits>=s['begin'])&(bits<s['begin']+s['bits'])]-s['begin']
    total+=len(var)
    if not test.get(i,{}).get('flips',0):
        assert not len(delta) and not len(var)
        continue
    r=test[i];seen+=1;changed+=len(delta)
    assert (len(var),var[0],var[-1])==(r['changed_bits'],r['firstbit'],r['lastbit'])
    assert (len(delta),delta[0])==(r['altered'],r['firstout'])
    if r['fixed']:assert not r['resize']
assert total==len(bits) and start==len(a)
print('changed blocks',seen,'payload bits',total,'decoded positions',changed,'all boundaries and counts verified',flush=True)
out=root/(name+'.raw')
b.tofile(out)
subprocess.run(['../../target/witness',dst,out],check=True)
