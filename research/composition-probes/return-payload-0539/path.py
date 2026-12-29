ret=src/'open/endpoint/out_scratch_flat/retained.rs'
# Pass the real flat tape, not only its ceiling.
change(flat,'''                    e.tape.limit,
                    rle_meta,''','''                    &mut e.tape,
                    rle_meta,''')
s=ret.read_text()
start=s.index('pub(super) fn position_nodes(')
end=s.index('#[cold]',start)
p=s[start:end].replace('tape_limit: usize,',"tape: &mut super::FlatSlice<'_>,")
p=p.replace('    if let Some(triple) = project_gaps','''    let (saved, tape_limit) = (tape.stop, tape.limit);
    if let Some(triple) = project_gaps''')
p=p.replace('a, tape_limit, meta)\n    {','a, tape, meta)\n    {')
p=p.replace('    // A declined attempt','''    tape.stop = saved;
    // A declined attempt''')
p=p.replace('    let most = 3 * ns + 3;','''    let tape_limit = tape.limit;
    let most = 3 * ns + 3;''')
p=p.replace('    let image = &mut hdr[..WORDS * ns];','''    if ns > tape_limit - tape.stop || hdr.len() < 5 * ns { return None; }
    let (image, drops) = hdr.split_at_mut(WORDS*ns);
    let mut ndrop=0;
    let mut at_x=0;''')
p=p.replace('        append!(pb, pp, 1, id);','''        while at_x < ns && strips_raw[3 * at_x] < end { at_x += 1; }
        if at_x < ns && strips_raw[3 * at_x] == end && (strips_raw[3 * at_x+2] >> 8) == entry[3] {
            let domain=at_x+1;
            // The corresponding B word stays zero. A needs its links
            // for unprocessed gap insertions until after ring closure.
            a[4*domain+2] |= id << 16;
            drops[ndrop]=domain as u32;
            ndrop+=1;
            removed+=entry[3];
            at_x+=1;
        } else {
            append!(pb, pp, 1, id);
        }''')
p=p.replace('    assert!(na >= 4','    if pb < 4 || removed >= n { return None; }\n    assert!(na >= 4')
p=p.replace('    let images = Images {',(d/'stitch.rs').read_text()+'\n    let images = Images {')
if mode=='export':
    p=p.replace('    let images = Images {','''    check_stitched(a,last as usize,tape,m,n-removed,ns,&drops[..ndrop],strips_raw,image);
    let images = Images {''')
    p=p.replace('    Some((last + 1, widest, removed))','''    eprintln!("stitch,{},{},{},{},{},{},{}",m,ns,ndrop,paths,tape.stop-256,removed,projection.queries);
    Some((last + 1, widest, removed))'''.replace('projection.queries','projection.rows'))
    # the projection borrow ends at gather
    p=p.replace('removed,projection.rows','removed,meta.hits.len()')
if mode!='export':
    p=p.replace('    let mut paths = 0;','').replace('        paths += 1;','')
assert 'let mut at_x' in p and 'let domain=at_x' in p and 'match' in p
ret.write_text(s[:start]+p+s[end:])
if mode=='export':append(ret,(d/'check_stitched.rs').read_text())
if arm=='d2':exec((d/'cell.py').read_text())
if arm=='d3':exec((d/'unequal.py').read_text())
