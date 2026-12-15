"""Build native speed screens in isolated temporary directories."""
from build import HERE, Path,sp
import sys
def build(arm,out):
    if arm=='middle':
        text=(HERE/'first.py').read_text()
        text=text.replace("'middle':'3'", "'middle':'5'")
        text=text.replace('    flags=[','''    mod=src/'open/first.rs'
    data=mod.read_text().replace('if mode == 3 {','if mode>=3 {')
    data=data.replace('    let setup = tick();',"""    let setup = tick();
    if mode==4{
        std::hint::black_box(&dense);
        super::wire_fwd_edges::<C,STRIDE>(out,&o.spill,heads,&o.bands,cursors,bits,false,&mut o.edges[..m],&mut []);
        c.frags_ns=delta(start,setup);c.fill_ns=delta(setup,tick());c.wire_ns=delta(start,tick());
        c.add();return true;
    }""")
    data=data.replace('if mode != 1 {','if mode!=1 && mode!=5 {').replace('mode == 1 ||','mode == 1 || mode==5 ||')
    mod.write_text(data)
    flags=[''')
    elif arm in ['stock','pages']:
        text=(HERE/'build.py').read_text()
    elif arm=='sparse':
        text=(HERE/'index.py').read_text()
    elif arm=='partial':
        text=(HERE/'first.py').read_text()
    else:
        raise ValueError(arm)
    text=text.replace("flags=['--edition'","flags=['-C','target-cpu=native','--edition'")
    g={'__name__':'wrapper','__file__':str(HERE/'native.py')}
    exec(compile(text,arm+'.py','exec'),g)
    if arm in ['stock','pages']:
        sys.argv=['build.py',str(out)]+(['--stock']if arm=='stock' else [])
        g['main']()
    elif arm=='middle':
        g['make'](Path(out),['meter'],'middle')
    elif arm=='partial':
        g['make'](Path(out),[],arm)
    else:g['make'](Path(out),[])
if __name__=='__main__':build(*sys.argv[1:])
