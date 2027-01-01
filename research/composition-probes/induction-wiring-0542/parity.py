"""From this directory after build.sh. Check seven Rust routes including bytes before errors."""
import bz2, hashlib, random, subprocess, sys
from pathlib import Path

work = Path(sys.argv[1])
arm = sys.argv[2]
data = work/'data'
invalid = work/'invalid'
invalid.mkdir(exist_ok=True)
rng = random.Random(542)
text = b''.join(b'{"type":"item","id":%d,"label":"%s"}\n' %
                (rng.randrange(700),rng.choice([b'a', b'b', b'c', b'xyzzy'*30])) for _ in range(6000))
one = bz2.compress(text, compresslevel=1)
run = bz2.compress(b'x'*700000 + bytes(range(256))*500)
valid = ['wiki','h06','random','records','pattern','runs','text']
cases = [b'', b'BZh0', b'BZh9', b'BZh91AY&SY', one+b'BZ', run+one[:-4]]
for b in [one,run,(data/'wiki.bz2').read_bytes()[:65000]]:
    cases.extend(b[:n] for n in [1,5,10,17,len(b)//3,len(b)-9,len(b)-1])
    for i in [0,3,6,10,13,14,15,16,17,18,len(b)//2,len(b)-5,len(b)-1]:
        cases.append(b[:i]+bytes([b[i] ^ 0x20])+b[i+1:])
    # CRC failure in a subsequent stream, after valid bytes have already escaped.
    cases.append(one+b[:10]+bytes([b[10]^1])+b[11:])
paths=[]
for i,b in enumerate(cases):
    path=invalid/f'{i:03}'
    path.write_bytes(b)
    paths.append(path)
import concurrent.futures

def compile_check(job):
    layout,source=job
    tree=work/(source+'-'+layout)
    flags=[] if layout=='D' else ['-C','llvm-args=-x86-align-branch-boundary=32',
                                  '-C','llvm-args=-x86-align-branch=fused+jcc+jmp']
    subprocess.run(['rustc','--edition=2021','-O','-C','lto=fat','-C','codegen-units=1',
                    *flags, '--extern', 'mibz2='+str(tree/'target/release/libmibz2.rlib'),
                    'check.rs','-o',tree/'check'],check=True)
with concurrent.futures.ThreadPoolExecutor(max_workers=3) as pool:
    list(pool.map(compile_check, [(l,a) for l in 'DJ' for a in ('base',arm)]))

for name in valid:
    p=data/(name+'.bz2')
    dest=Path(str(p)+'.out')
    if dest.exists():
        continue
    with dest.with_suffix('.partial').open('wb') as f:
        subprocess.run(['lbzip2','-n','2','-dc',p],stdout=f,check=True)
    dest.with_suffix('.partial').replace(dest)

for layout in ('D','J'):
    for source in ('base',arm):
        tree = work/(source+'-'+layout)
        binary = tree/'check'
        def call(mode, files):
            return subprocess.check_output([binary,mode,*files])
        raw = call('invalid',paths)
        signature=[]
        offset=0
        for i in range(len(paths)):
            for api in range(7):
                end=raw.index(b'\n',offset)
                line=raw[offset:end].decode()
                n=int(line.split('\t')[1])
                offset=end+1+n
                signature.append(f'{i}\t{line}\t'+hashlib.sha256(raw[end+1:offset]).hexdigest())
        assert offset == len(raw)
        if source=='base':
            reference=raw
            if layout=='D':
                Path('errors.tsv').write_text('\n'.join(signature)+'\n')
        assert raw == reference, (layout,source,'error mismatch')
        print(layout,source,len(cases),'malformed cases',hashlib.sha256(raw).hexdigest(),flush=True)
        for name in valid:
            path=data/(name+'.bz2')
            lines=call('valid',[path]).decode().splitlines()
            assert len(lines)==7
            print(layout,source,name,len(lines),lines[0].split('\t')[1],flush=True)
