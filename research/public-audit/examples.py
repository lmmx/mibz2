import bz2, os, pathlib, re, subprocess, sys, tempfile
P=pathlib.Path
lib=P(sys.argv[1]).resolve()
proof=P(__file__).resolve().with_name('contract.rs')
with tempfile.TemporaryDirectory() as tmp:
    for folder in sys.argv[2:]:
        root=P(folder).resolve()
        def run(source):
            P(tmp,'w.rs').write_text(source)
            subprocess.run(['rustc','--edition=2021','-L',str(lib),'--extern','mibz2='+str(lib/'libmibz2.rlib'),'w.rs'],cwd=tmp,check=True)
            subprocess.run(['./w'],cwd=tmp,check=True,timeout=90)
        raw=bytes(range(256))*1200
        P(tmp,'raw').write_bytes(raw+raw)
        P(tmp,'file.bz2').write_bytes(bz2.compress(raw,1)*2)
        for path in ['README.md','docs/site/getting-started/quickstart.md','docs/site/reference/rust.md']:
            src=(root/path).read_text()
            rust=re.search(r'```rust\n(.*?)```',src,re.S)[1]
            if 'fn main' not in rust:
                rust='fn main()->Result<(), Box<dyn std::error::Error>> {\n'+rust+'Ok(())\n}'
            run(rust)
            print(root.name,path,'Rust OK',flush=True)
            if path=='README.md':
                py=re.search(r'```python\n(.*?)```',src,re.S)[1]
                r=subprocess.run([sys.executable,'-c',py],cwd=tmp,capture_output=True,text=True)
                print('Python',r.stderr.splitlines()[-1] if r.returncode else 'OK',flush=True)
    run(proof.read_text())
