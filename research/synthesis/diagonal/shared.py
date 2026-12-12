"""Transform only a fresh archived crate. No production files are modified."""
from pathlib import Path
d=Path(__file__).resolve().parent
def replace(s,a,b):
    assert s.count(a)==1,a
    return s.replace(a,b)
p=Path('src/lib.rs')
s=p.read_text()
k='        let done = s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k);'
p.write_text(replace(s,k,'''        if open::transport(&s.runs,n,orig_ptr,&mut out).is_some(){
            let computed=crate::crc::crc32(&out,k);
            if computed!=crc {return Err(ErrorKind::BlockCrc{stored:crc,computed})}
            #[cfg(audit)]eprintln!("admit {n}");
            return Ok(out);
        }
        out.clear();
'''+k))
p=Path('src/open/lanes.rs')
s=p.read_text()
w=s[s.index('pub(super) fn walk('):s.index('\n#[cfg(test)]\nmod tests')]
w=replace(w,'pub(super) fn walk','pub(super) fn projected')
w=replace(w,') {\n    let m = edges.len();',') -> bool {\n    let m = edges.len();')
w=replace(w,'let (bad, ends, tail_span) = (w.bad,','let (bad, ends, tail_span) = (w.bad || w.steps != m,')
k='''        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);
        return;'''
assert w.count(k)==2
w=w.replace(k,'        return false;')
w=replace(w,'if cycle_bytes == 0 || cycle_bytes > n {','if num_cycle!=ANCHORS || ends[seg]!=mark || cycle_bytes!=n {')
w=replace(w,'    repeat(n, out);','    out.len()==n')
p.write_text(s+'\n'+w)
