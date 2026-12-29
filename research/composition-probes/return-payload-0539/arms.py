if framed:
    if arm.startswith('fj'):exec((d/'symbol_stage.py').read_text())
    elif arm.startswith('fi'):exec((d/'index_stage.py').read_text())
    elif arm=='fh3s':
        exec((d/'chart_patch.py').read_text())
        exec((d/'address_finish.py').read_text())
    elif arm.startswith('fh'):exec((d/'chart_stage.py').read_text())
    elif arm!='fr':exec((d/'after_frames.py').read_text())
elif arm=='dump':
    before(op,'let heads = ranks.queues.heads.as_ref()?;', 'dump_fixture(&self.open, ranks, work, bits);')
    append(op,(d/'dump.rs').read_text())
elif arm.startswith("jump"):
    before(op,"Some((stats, r.mark, bits))", """jump::bench(r,out,&self.bands,&cursors,bits,&self.edges[..m as usize]);""")
    append(op,"mod jump;")
    shutil.copy(d/"jump.rs",src/"open/jump.rs")
elif arm.startswith("e"):
    exec((d/"packet_stage.py").read_text())
elif arm.startswith("d"):
    exec((d/"path.py").read_text())
elif arm.startswith("c"):
    if arm!='c2':
        exec((d/"overlay.py").read_text())
    if arm in ('c2','c3'):
        exec((d/"unite.py").read_text())
else:
    raise ValueError(arm)
if arm=='jump34':
    append(src/'open/outq.rs',(d/'parts.rs').read_text())
    j=src/'open/jump.rs'
    append(j,(d/'fuse.rs').read_text())
    s=j.read_text().replace('1 << bits];','(1 << bits).max(65536)];').replace('[0, 1, 2]', '[0,3,4]').replace('[2, 1, 0]','[4,3,0]')
    s=s[:s.index('            super::wire_fwd_edges')] + '''
            if arm==3 {fused::<false>(r,out,bands,cursors,bits,&mut v)}
            else if arm==4 {fused::<true>(r,out,bands,cursors,bits,&mut v)}
            else {''' +s[s.index('super::wire_fwd_edges'):s.index('            let u = Instant::now();')]+'''}
            let u=Instant::now();
            '''+s[s.index('let result = if arm'):]
    j.write_text(s)
if arm=='jump5':
    j=src/'open/jump.rs'
    s=j.read_text().replace('[0, 1, 2]', '[0,5]').replace('[2, 1, 0]','[5,0]').replace('2 => compress::<$n, true>', '5 => frame::<$n>').replace('arm == 2','arm == 5')
    j.write_text(s)
    append(j,(d/'frame.rs').read_text())
