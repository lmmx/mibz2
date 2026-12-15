from stage import Path,sys,HERE,overlay,shutil,sp
d=Path(sys.argv[1]).resolve()
shutil.copytree(d.parent/'owned/src',d/'src',dirs_exist_ok=True)
overlay(d/'src')
o=d/'src/open.rs'
body=o.read_text().split('impl Kernel {\n    fn split_decode(')[1].split('        let (stats,mark,bits)')[0]
probe=(HERE/'probe.rs').read_text()
if 'events' in sys.argv:
    probe=probe.replace('t.split.records','t.split.events.iter().map(|v|(v>>8).div_ceil(127) as usize).sum::<usize>()').replace('t.split.runs','t.split.events.len()').replace('t.split.strips.len()','t.split.events.iter().filter(|v|**v>>8>16).count()+usize::from(c.thick>t.split.events.iter().filter(|v|**v>>8>16).count())').replace('n-t.split.rows as usize','c.retained').replace('t.split.thin.len()','t.split.events.len()').replace('t.split.thin.capacity()*2','t.split.events.capacity()*4').replace('thin {}','events {}')
o.write_text(o.read_text()+'impl Kernel { fn split_only('+body.replace('out:&mut Vec<u8>){','out:&mut Vec<u8>)->(First,usize,outq::Heads,bool){')+' (f,ns,heads,meta.over()) } }\n'+probe)
with (d/'src/lib.rs').open('a') as f:f.write('\nfn main(){open::probe()}\n')
sp.run(['rustc','--edition','2021','-C','target-cpu=native','-C','opt-level=3','-C','codegen-units=1','--cfg','feature="out-scratch-flat"','--crate-name','mibz2','src/lib.rs','-o','probe'],cwd=d,check=True)
