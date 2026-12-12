"""Run on a temporary archive. Use the actual parser for all refusals."""
from pathlib import Path
import subprocess,sys
d=Path(__file__).resolve().parent
arm=sys.argv[1]
assert arm in ('tour','edit','flat','joined')
script='widths' if arm in ('flat','joined') else 'replication'
args=['seams'] if arm in ('joined','edit') else []
subprocess.run([sys.executable,str(d.parent/script/'adapt.py'),*args],check=True)
def change(s,x,y):
    assert s.count(x)==1,(x,s.count(x))
    return s.replace(x,y)
if not args:sys.exit(0)
p=Path('src/lib.rs')
s=p.read_text()
key='        let done = s.inverse.invert_runs(&s.runs, n, b.orig_ptr, &mut s.ll, k);'
s=change(s,key,'''        if out.is_empty(){
            if open::transport(&s.runs,n,b.orig_ptr,out).is_some(){
                let computed=crate::crc::crc32(out,k);
                if computed!=b.crc {out.clear();return Err(ErrorKind::BlockCrc{stored:b.crc,computed});}
                #[cfg(audit)]eprintln!("admit {n}");
                return Ok(computed);
            }
            out.clear();
        }
'''+key)
p.write_text(s)
if arm!='joined':sys.exit(0)
p=Path('src/open/endpoint.rs')
s=p.read_text()
s=change(s,'        if v.len() < SPACE + 32 {','        v.truncate(SPACE+32);\n        if v.len() < SPACE + 32 {')
s=change(s,'let bytes = len + prefix;','let bytes = len + prefix + 2*usize::from(len>=16);')
s=change(s,'        ((len.min(ESC) as u32) << 19) | p as u32','''        if len>=16 { self.v[p+len+1]=0; }
        ((len.min(ESC) as u32) << 19) | p as u32''')
s=change(s,'''            let mut arr = super::long_slot(p as u32, (p + n) as u32);
            arr[8] = c;
            slots.push(arr);''','''            // An existing seal may belong to a different terminal.
            let q = if self.v[p+n+1]==0 || self.v[p+n]==c {
                self.v[p+n+1]=1;
                p
            } else {
                let q=self.stop;
                if q+n+1>SPACE {return self.fail();}
                self.stop+=n+1;
                self.v.copy_within(p..p+n,q);
                q
            };
            self.v[q+n]=c;
            slots.push(super::long_slot(q as u32,(q+n+1) as u32));''')
s=change(s,'                let code = e.tape.seal(','''                stats.thick_area+=width as usize * e.tape.get(node_word).1;
                let code = e.tape.seal(''')
p.write_text(s)
p=Path('src/open.rs')
s=change(p.read_text(),'        let (expected, r) = compile_seams(','        if k.failed{return None;}\n        let (expected, r) = compile_seams(')
p.write_text(s)
