"""Generate small paid production-source deltas, outside the checked-out decoder."""
from build import Path,sp,io,tarfile,SOURCE,change
import sys
def build(root,name):
    d=Path(root).resolve()/name
    d.mkdir(parents=True,exist_ok=True)
    src=sp.check_output(['git','-C',sp.check_output(['git','rev-parse','--show-toplevel']).strip(),'archive',SOURCE+':src'])
    with tarfile.open(fileobj=io.BytesIO(src)) as t:t.extractall(d/'src',filter="data")
    (d/'plain').touch()
    tour=d/'src/open/out_tail_tour.rs'
    op=d/'src/open.rs'
    for arm in name.split('_'):
        s=tour.read_text()
        if arm.startswith('limit'):
            x=int(arm[5:])
            assert 0<x<=16
            op.write_text(change(op.read_text(),'const LIMIT: u32 = 16;',f'const LIMIT: u32 = {x};'))
        elif arm.startswith('lanes'):
            s=change(s,'const LANES: usize = 8;',f'const LANES: usize = {int(arm[5:])};')
        elif arm.startswith('anchors'):
            s=change(s,'const N: usize = 96;',f'const N: usize = {int(arm[7:])};')
        elif arm=='scan':
            r=d/'src/rle.rs'
            a=r.read_text()
            i=a.index('    // whole 32-position windows',a.index('unsafe fn find_runs_avx2'))
            j=a.index('        let j = i + m.trailing_zeros()',i)
            t=a[a.index('        // SAFETY: `i + 96 <= n`, so'):a.index('        let v3 = _mm256_loadu_si256(p.add(i + 33)')].replace('i + 96 <= n','i + 65 <= n')
            assert t.count('_mm256_loadu_si256')==3
            r.write_text(a[:i]+'''    // Test 62 starts by intersecting three shifted adjacent-equality masks.
    while i + 65 <= n {
'''+t+'''        let v3 = _mm256_loadu_si256(p.add(i + 33) as *const __m256i);
        let m1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(v2,v3)) as u32 as u64;
        let eq = m0 | (m1 << 32);
        let m = eq & (eq >> 1) & (eq >> 2);
        if m == 0 {i+=62; continue;}
'''+a[j:])
        elif arm.startswith('lit') or arm.startswith('spell'):
            literals=arm.startswith('lit')
            n=int(arm[3:] if literals else arm[5:])
            for tail in [False,True]:
                a='    for &word in evac {' if tail else '                for (wi, &word) in cur_buf[..cnt].iter().enumerate() {'
                b='    finish(d, n, out)' if tail else '                p = next_p;'
                i=s.index(a)
                j=s.index(b,i)
                block=s[i+len(a):j]
                source='evac' if tail else '&cur_buf[..cnt]'
                body=f'''    for (group,chunk) in ({source}).chunks({n}).enumerate() {{
        if let Ok(xs) = <&[_;{n}]>::try_from(chunk) {{
'''
                if literals:
                    body+=f'''            if xs.iter().fold(0,|acc,&x|acc|x) < 256 && d + {n} <= n {{
                out[d..d+{n}].copy_from_slice(&xs.map(|x|x as u8));
                d+={n};
                continue;
            }}
'''
                else:
                    body+=f'''            let lengths=xs.map(|x|widths[x as usize]);
            if lengths.iter().fold(0,|acc,&x|acc|x) != LONG && d + {n}*INLINE <= n {{
                for k in 0..{n} {{
                    out[d..d+INLINE].copy_from_slice(&slots[xs[k] as usize]);
                    d+=lengths[k] as usize;
                }}
                continue;
            }}
'''
                body+='        }\n        for (offset,&word) in chunk.iter().enumerate() {\n'
                body+=f'            let wi=group*{n}+offset;\n' if not tail else '            let _=(group,offset);\n'
                if tail:block=block.replace('            break;', '            return finish(d,n,out);')
                s=s[:i]+body+block+'    }\n'+s[j:]
        elif arm=='confirm':
            p=d/'src/pooled.rs'
            a=p.read_text()
            i=a.index('    for d in (1..=32u8).rev()')
            j=a.index('\n}',i)
            p.write_text(a[:i]+'''    for p in PATTERNS.iter().rev().filter(|p| p.u_ne == u && !p.end) {
        let bit=(q as u64)*8-p.d as u64;
        if read48(data,bit)==Some(BLOCK_MAGIC){out.push(bit)}
    }'''+a[j:])
        elif arm=='h11':
            p=d/'src/huff.rs'
            a=change(p.read_text(),'LUT_BITS: u32 = 10;', 'LUT_BITS: u32 = 11;')
            a=change(a,'(54 - d_w)','(64 - LUT_BITS - d_w)')
            p.write_text(a.replace('; 11]', '; 12]'))
            p=d/'src/bits.rs'
            p.write_text(change(p.read_text(),'(e & 15) <= 10', '(e & 15) <= 11'))
        elif arm.startswith('win'):
            p=d/'src/pooled.rs'
            p.write_text(change(p.read_text(),'WINDOW_PER_WORKER: usize = 4;',f'WINDOW_PER_WORKER: usize = {int(arm[3:])};'))
        elif arm.startswith('tile'):
            p=d/'src/rle.rs'
            p.write_text(change(p.read_text(),'const TILE: usize = 64 << 10;',f'const TILE: usize = {int(arm[4:])} << 10;'))
        elif arm in ['head','full','half','room']:
            from lend import lend
            lend(d/'src/pooled.rs',arm)
        elif arm=='back':
            p=d/'src/rle.rs'
            a=p.read_text()
            p.write_text(change(a,'    let first = first as usize;', '''    if shift > 0 {
        // Gaps that move left go first, in ascending order. Gaps that
        // move right go last, in descending order. A left-moving gap
        // cannot hit an earlier right-moving source because its own
        // destination follows that earlier gap's entire destination.
        // The run records contain everything needed to do fills last.
        if len>n {buf.resize(len,0);}
        let mut prior=0usize;
        let mut dst=0usize;
        for &(off,_,count) in runs.iter(){
            let i=off as usize;
            if prior>dst && prior<i {buf.copy_within(prior..i,dst);}
            dst+=i-prior+4+count as usize;
            prior=i+5;
        }
        if prior>dst && prior<n {buf.copy_within(prior..n,dst);}
        let (mut end, mut output)=(n,len);
        for &(off,_,count) in runs.iter().rev(){
            let start=off as usize+5;
            let d=output-(end-start);
            if d>start && start<end {buf.copy_within(start..end,d);}
            output=d-4-count as usize;
            end=start-5;
        }
        let mut delta=0isize;
        for &(off,c,count) in runs.iter(){
            let pos=(off as isize+delta) as usize;
            buf[pos..pos+4+count as usize].fill(c);
            delta+=count as isize-1;
        }
        buf.truncate(len);
        return Ok(super::crc::crc32(buf,k));
    }
    let first = first as usize;'''))
        elif arm=='only':
            p=d/'src/pooled.rs'
            a=p.read_text()
            p.write_text(change(a,'        s[u >> 6] |= 1 << (u & 63);','        if !PATTERNS[i].end {s[u >> 6] |= 1 << (u & 63);}'))
        elif arm=='aff':
            p=d/'src/pooled.rs'
            p.write_text(change(p.read_text(),'new(Pool::new(data, workers, false, &[]))','new(Pool::new(data, workers, true, &[]))'))
        elif arm=='control':pass
        else:
            raise ValueError(arm)
        tour.write_text(s)
    sp.run(['rustc','--edition','2021','-C','target-cpu=native','-C','opt-level=3','-C','codegen-units=1','--cfg','feature="out-scratch-flat"','--cfg','stock','--crate-name','mibz2','--crate-type','rlib','src/lib.rs'],cwd=d,check=True)
if __name__=='__main__':build(*sys.argv[1:])
