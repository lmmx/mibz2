assert arm in ('fi1','fi2')
ret=flat.parent/'out_scratch_flat/retained.rs'
engine=ret.with_name('indexed.rs')
shutil.copy(d/'indexed.rs',engine)
# Same initial positioning, gap trimming and sparse RLE intersections.
# Change the output writes in the one pass which was already paid.
s=ret.read_text()
a=s.index('fn project_gaps(')
b=s.index('#[cold]',a)
r=s[a:b].replace('fn project_gaps(', 'pub(super) fn indexed_gaps(')
r=r.replace('[last | ((id + 1) << 16), 0, w, flat_atom(c as u8)]','[id, id | (w << 16), last, flat_atom(c as u8)]')
r=r[:r.index('    // The positive A list')]+(d/'index_begin.rs').read_text()+r[r.index('    let (mut l, mut r, mut after)'):]
r=r[:r.index('    macro_rules! g_only')]+(d/'index_gap.rs').read_text()+r[r.index('    // An unequal end'):]
r=r.replace('append!(pb, pp, 1, id);','bottom!(id);')
r=r[:r.index('    // Close A and B')]+(d/'index_close.rs').read_text()+r[r.index('    let images = Images'):]
assert 'append!' not in r and 'id, id | (w << 16)' in r
append(ret,'#[allow(clippy::too_many_arguments)]\n'+r)
append(flat,'mod indexed;')
before(flat,'let mut removed_mass = 0u32;', 'let mut by_index=false;')
before(flat,'let (count, width, skip) = retained::position_nodes(','''if ns<=5460 && e.a.len()>=4*16384 && e.tape.limit==FLAT_SPACE {
                    if let Some((count,width,skip))=retained::indexed_gaps(
                        ns,n,m,thin,thick,strips,hdr,e.a,e.tape.limit,rle_meta
                    ){
                        assert!(count<=16384 && width<=CERTIFIED_WIDTH);
                        by_index=true;
                        removed_mass=skip;
                        return (count,width);
                    }
                }''')
change(flat,'''let (mut remaining, mut steps) = (n - removed_mass, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {''','''let (mut remaining, mut steps) = (n - removed_mass, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if by_index {
            stats.steps=indexed::meet(e.a,&mut e.tape,remaining,stats.retained as u32)?;
        } else if spirals {''')
if mode=='export':
    append(engine,(d/'index_audit.rs').read_text())
    for tag,snip in {
        'START':'let mut model=Shadow::new(v, left, rows);',
        'FRONT':'model.tops(x,y,t);',
        'SELF':'model.diagonal(x,y);',
        'PRODUCT':'model.replace(x,y,product,t);',
        'END':'model.finish(v,t,x,y,steps);',
    }.items():change(engine,'// CHECK_'+tag,snip)
if arm=='fi2':exec((d/'index_copy.py').read_text())
