"""Build an isolated default-feature overlay. Run from repository root."""
import io,tarfile,subprocess,sys,tomllib,os,shutil
from pathlib import Path
base='cb1d3f1beb1ce35c269798c526f4488a40e6f488'
d=Path(__file__).resolve().parent
w=Path(sys.argv[1]).resolve()
arm,mode=sys.argv[2:4]
dst=w/(arm+'-'+mode)
tree=w/('src-'+dst.name)
tree.mkdir(parents=True,exist_ok=False)
extra=['Cargo.lock','tests','examples','benches','rust-toolchain.toml','README.md'] if mode=='tree' else []
with tarfile.open(fileobj=io.BytesIO(subprocess.check_output(['git','archive',base,'src','Cargo.toml','research/composition-probes/cycle-tape-emitter-i9/src',*extra]))) as t:
    t.extractall(tree,filter='data')
src=tree/'src'
lib=src/'lib.rs'
op=src/'open.rs'
flat=src/'open/endpoint/out_scratch_flat.rs'
tour=src/'open/out_tail_tour/program.rs'
cont=src/'placed/contiguous.rs'
def change(path,old,new,n=1):
    s=path.read_text()
    assert s.count(old)==n,(old,s.count(old))
    path.write_text(s.replace(old,new))
def append(path,code):
    with path.open('a') as f:f.write('\n'+code+'\n')
def before(path,at,code):
    change(path,at,code+'\n'+at)
def after(path,at,code):
    change(path,at,at+'\n'+code)
framed = arm=='fr' or arm.startswith('f')
if framed:
    import frame_control
    frame_control.apply(tree,base)
if mode in ('probe','export') and framed:
    exec((d/'frame_probe.py').read_text())
elif mode in ('probe','export'):
    append(cont,(d/'serial.rs').read_text())
    append(lib,'use placed::contiguous::serial;')
    before(op,'let built = self.open.construct_ranks','crate::stamp(1);')
    before(op,'let heads = ranks.queues.heads.as_ref()?;', '''crate::stamp(6);
    crate::put(9, &[n,stats.retained,stats.thick,stats.open_nodes,stats.steps,stats.bands,self.open.lens.len(),self.open.spelling.len(),bits as usize]);''')
    before(op,'kernel_hit!(RankBuilt);\n        stats.bands = self.bands.len();','crate::stamp(5);')
    before(flat,'let (mut remaining, mut steps) = (n - removed_mass, 0);','crate::stamp(2);')
    before(flat,'let live_nodes_words = L::STRIDE * e.nodes as usize;\n        let tape = e.tape;\n        // `hdr`','crate::stamp(4); crate::put(18,&[e.tape.stop,removed_mass as usize]);')
    before(tour,'self.record(&mut o.edges[..m]', 'crate::stamp(7);')
    after(tour,'self.len = end;', '''crate::stamp(8);
    crate::put(20,&[self.slots.len(),self.long.len(),scratch.len()]);
    if crate::census() {
        let mut f=[0usize;9];
        for &edge in &o.edges[..m] {
            let c=(edge>>bits) as usize;
            let l=if self.widths[c]==super::super::LONG {super::super::long_word(&self.slots[c],&self.long).len()}else{self.widths[c] as usize};
            f[match l {0=>0,1=>1,2..=4=>2,5..=8=>3,9..=16=>4,17..=32=>5,33..=64=>6,65..=128=>7,_=>8}]+=1;
        }
        crate::put(23,&f);
    }''')
    append(lib,(d/'probe.rs').read_text())
elif mode in ('loan','damage'):
    pass
elif mode=='cache':
    exec((d/'markers.py').read_text())
elif mode=='direct':
    append(lib,(d/'direct.rs').read_text())
elif mode!='tree':
    raise ValueError(mode)
if mode=='export' and not framed:
    before(op,'let heads = ranks.queues.heads.as_ref()?;', 'dump_fixture(&self.open, ranks, work, bits);')
    append(op,(d/'dump.rs').read_text())
    after(tour,'self.len = end;','self.witness(&o.edges[..m],scratch,root,bits);')
    append(tour,(d/'review_export.rs').read_text())
if arm!='stock':
    exec((d/'arms.py').read_text())
if mode=='damage':exec((d/'damage_stage.py').read_text())
if mode=='loan':exec((d/'loan_stage.py').read_text())
if mode=='tree':
    print(tree)
    sys.exit(0)
features=tomllib.loads((tree/'Cargo.toml').read_text())['features']
select={'default'}
while True:
    x=select.union(*(features[f] for f in select))
    if x==select:break
    select=x
flags=sum((['--cfg',f'feature="{f}"'] for f in sorted(select)),[])
cmd=['rustc','--edition=2021','--crate-name','mibz2','-Copt-level=3','-Ccodegen-units=1','-Clto=fat','-Cdebuginfo=line-tables-only',*flags,*sys.argv[4:],str(lib),'-o',str(dst)]
subprocess.run(cmd,check=True)
