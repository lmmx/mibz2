"""Produce standalone decoder overlay, leaving the checked-out src untouched."""
from pathlib import Path
import argparse, subprocess as sp, tarfile, io
HERE = Path(__file__).resolve().parent
SOURCE="6fc36e598d4880237ea034b8c90ccd219718fa9b"
def change(s, before, after, count=1):
    assert s.count(before)==count,(before,s.count(before))
    return s.replace(before,after)
def overlay(d):
    lib=d/'lib.rs'
    s=lib.read_text()
    s=change(s,'mod rle;', 'mod rle;\npub mod frontier_lite;')
    line='        let done = s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k);'
    s=change(s,line,'''        frontier_lite::start(crc,n,orig_ptr,k);
        let mut done = s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k);
        let completed = match frontier_lite::take() {
            frontier_lite::Status::Finished(x) => Some(x),
            frontier_lite::Status::Retry => {
                out.clear();
                done = s.inverse.invert_runs(&s.runs,n,orig_ptr,&mut out,k);
                None
            },
            _ => None
        };''')
    line='        let computed = rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k);'
    s=change(s,line,'''        let computed = completed.unwrap_or_else(||
            rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k));''')
    lib.write_text(s)
    r=d/'rle.rs'
    r.write_text(change(r.read_text(),'\nfn find_runs(', '\npub(crate) fn find_runs('))
    r.write_text(change(r.read_text(),'    if shift > n {','''    #[cfg(audit)] crate::frontier_lite::count_stock(n,shift,runs);
    if shift > n {'''))
    (d/'frontier_lite.rs').write_bytes((HERE/'frontier_lite.rs').read_bytes())
    file=d/'open'/'out_tail_tour.rs'
    s=file.read_text()
    # After phase 1, only for an owned output loan, elect the alternative speller.
    a=s.index('        let ok = self.spell_out')
    b=s.index('        if !ok',a)
    call=s[a:b].replace('let ok = self.spell_out','return self.live_out').replace('&path,','&mut st, &path,')
    s=s[:a]+'''        if let Some(mut st) = crate::frontier_lite::begin() {
'''+call+'''        }
'''+s[a:]
    a=s.rindex('    #[inline(never)]',0,s.index('    fn spell_out'))
    b=s.index('    // -----',a)
    body=s[a:b].replace('fn spell_out','fn live_out').replace('        &self,','        &self, st: &mut crate::frontier_lite::Cursor,')
    body=body.replace('spell_evac_u32::<FLAT_LONG>(', 'live_evac::<FLAT_LONG>(st,')
    body=change(body,'''                            out[d..n].copy_from_slice(&value[..n - d]);
                            return finish(n, n, out);''','''                            return st.retry();''')
    body=change(body, '                p = next_p;', '''                if !st.page(out,&mut d,Some(safe_top),n,false) {return st.retry()}
                p = next_p;''')
    body=change(body,'        finish(d, n, out)','        st.complete(out, d, n)')
    c=s.index('    for &word in evac {', b)
    e=s.index('    finish(d, n, out)',c)
    loop=change(s[c:e], '            break;', '            return st.retry();')
    loop=change(loop,'''                out[d..n].copy_from_slice(&value[..n - d]);
                return finish(n, n, out);''','''                return st.retry();''')
    pos=s.index('\n/// The end of phase 2',e)
    s=s[:pos]+'''
#[inline(never)]
fn live_evac<const FLAT_LONG:bool>(st:&mut crate::frontier_lite::Cursor,
    all:&[u32], mut d:usize, slots:&[[u8;INLINE]], widths:&[u8], long:&[u8], raw_n:usize, out:&mut Vec<u8>) -> bool {
    for evac in all.chunks(PAGE_CODES) {
        let n=st.ceiling(raw_n);
        if out.len()<n+INLINE {out.reserve_exact(n+INLINE-out.len());out.resize(n+INLINE,0)}
'''+loop+'''
        if !st.page(out,&mut d,None,raw_n,false) {return st.retry()}
    }
    st.complete(out,d,raw_n)
}
'''+s[pos:]
    s=s[:b]+body+s[b:]
    file.write_text(s)
def main():
    p=argparse.ArgumentParser()
    p.add_argument('dest',type=Path)
    p.add_argument('--pin',default=SOURCE)
    p.add_argument('--cfg',action='append',default=[])
    p.add_argument('--test',action='store_true')
    p.add_argument('--stock',action='store_true')
    a=p.parse_args()
    d=a.dest.resolve()
    d.mkdir(parents=True,exist_ok=True)
    src=sp.check_output(['git','-C',sp.check_output(['git','rev-parse','--show-toplevel']).strip(),'archive',a.pin+':src'])
    with tarfile.open(fileobj=io.BytesIO(src)) as t:
        t.extractall(d/'src',filter="data")
    if not a.stock:overlay(d/'src')
    flags=['--edition','2021','-C','opt-level=3','-C','codegen-units=1','--cfg','feature="out-scratch-flat"']
    for cfg in a.cfg+(['stock'] if a.stock else []):flags+=['--cfg',cfg]
    def rust(args):
        sp.run(['rustc',*flags,*args],cwd=d,check=True)
    rust(['--crate-name','mibz2','--crate-type','rlib','src/lib.rs'])
    rust([HERE/'main.rs','--extern','mibz2=libmibz2.rlib','-o','test'])
    if a.test:
        for name in ['Cargo.toml','Cargo.lock']:
            (d/name).write_bytes(sp.check_output(['git','show',a.pin+':'+name]))
        for name in ['examples','tests','benches']:
            with tarfile.open(fileobj=io.BytesIO(sp.check_output(['git','-C',sp.check_output(['git','rev-parse','--show-toplevel']).strip(),'archive',a.pin+':'+name]))) as tar:
                tar.extractall(d/name,filter='data')
        sp.run(['cargo','test','--lib','--release','--offline','--locked'],cwd=d,check=True)
if __name__=='__main__':main()
