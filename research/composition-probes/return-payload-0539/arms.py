if arm=='dump':
    before(op,'let heads = ranks.queues.heads.as_ref()?;', 'dump_fixture(&self.open, ranks, work, bits);')
    append(op,(d/'dump.rs').read_text())
elif arm.startswith("jump"):
    before(op,"Some((stats, r.mark, bits))", """jump::bench(r,out,&self.bands,&cursors,bits,&self.edges[..m as usize]);""")
    append(op,"mod jump;")
    shutil.copy(d/"jump.rs",src/"open/jump.rs")
else:
    raise ValueError(arm)
