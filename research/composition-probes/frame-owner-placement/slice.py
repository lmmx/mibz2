"""Reuse the pinned constructor and tour bodies. Only their storage contracts change."""
from pathlib import Path
import shutil

HERE = Path(__file__).resolve().parent

def replace(s,a,b,n=1):
    if s.count(a)!=n:raise ValueError((a,s.count(a),n))
    return s.replace(a,b)

def methods(src):
    f=src/"open.rs"
    s=f.read_text()
    c=s[s.index('    fn construct_capped<'):s.index('    /// Research only (`ideal-construction`, `fused-interval-cut`): `construct_capped`')]
    c=replace(c,'fn construct_capped','fn construct_slice')
    c=replace(c,'&mut Vec<u8>','&mut [u8]')
    first=c.index("        // the walk's buffer")
    end=c.index("        let (f, ns, heads, over)")
    c=c[:first]+"        debug_assert_eq!(out.len(), n as usize);\n"+c[end:]
    c=replace(c,'    fn construct_slice','    #[allow(clippy::too_many_arguments)]\n    fn construct_slice')
    s+='\nmod into;\n\nimpl Kernel {\n'+c+'}\n'
    f.write_text(s)
    shutil.copyfile(HERE/"into.rs",src/"open/into.rs")
    f=src/"open/out_tail_tour.rs"
    s=f.read_text()
    call=s[s.index("    pub(super) fn try_walk("):s.index("    #[inline(never)]\n    #[allow(clippy::too_many_arguments)]\n    fn run_out_u16_v2(")]
    spell=s[s.index("    fn spell_out_u16_v2<"):s.index("    // 6. PoolU16:")]
    spell=spell[:spell.rindex('    // ----')]
    evac=s[s.index("fn spell_evac_u32<"):s.index("/// The end of phase 2")]
    call=replace(call,'        if out.len() < n + INLINE {\n            out.resize(n + INLINE, 0);\n        }','        if out.len() != n { return false; }')
    evac=replace(evac,'            out[d..d + INLINE].copy_from_slice(&slots[w]);','''            if d + INLINE <= n {
                out[d..d + INLINE].copy_from_slice(&slots[w]);
            } else {
                out[d..n].copy_from_slice(&slots[w][..n-d]);
            }''')
    # Late refusal always restarts construction from run records. It never
    # walks the partially overwritten links of an evacuated short cycle.
    body='\nimpl Arena {\n'+call+'\n'+spell+'\n}\n#[inline(never)]\n'+evac
    body=body.replace('&mut Vec<u8>','&mut [u8]').replace('try_walk','slice_walk')
    body=body.replace('spell_out_u16_v2','slice_spell').replace('spell_evac_u32','slice_evac')
    body=replace(body,'return finish(n, n, out);','return true;',2)
    body=replace(body,'finish(d, n, out)','d >= n',2)
    f.write_text(s+body)

def writer(src):
    mod=src/"placed/contiguous"
    shutil.copyfile(HERE/"repair.rs",mod/"repair.rs")
    linear=mod.with_suffix(".rs").read_text()
    fn=linear[linear.index('    fn plan('):linear.index('impl Buffer {')]
    fn=replace(fn,'    fn plan(', '    fn put(')
    fn=replace(fn,'        k: Kernels,','        k: Kernels,\n        dst: &mut [u8],')
    anchor="            buf.pre.reserve(n.saturating_sub(buf.pre.len()));"
    fn=replace(fn,anchor,'''            if s.inverse.direct_slice(&s.runs, n, ptr, dst) {
                self.syms = b.syms;
                let (len, sum)=repair::finish(dst,n,&mut buf.runs,k)?;
                if sum != b.crc { return None; }
                #[cfg(probe_counts)]
                eprintln!("into {n} {len}");
                return Some(Plan{end:br.bit_pos(),level,len,crc:b.crc});
            }
'''+anchor)
    fn=replace(fn,'        Some(Plan {','''        if len > dst.len() || buf.finish(&mut dst[..len], k)? != b.crc {
            return None;
        }
        Some(Plan {''')
    with mod.with_suffix(".rs").open("a") as f:
        f.write("\nmod repair;\nimpl Decoder {\n"+fn+"\npub mod slice;\n")
    s=(HERE/"frame.rs").read_text()
    lo=s.index("        let p = dec.plan(")
    hi=s.index("        *plan = Some(p);")
    s=s[:lo]+'''        let p = dec.put(data, bits[i], levels[i], buf, k, tail)?;
        if p.len == 0 || p.len > tail.len() { return None; }
        let (_,rest)=tail.split_at_mut(p.len);
'''+s[hi:]
    (mod/"slice.rs").write_text(s)
