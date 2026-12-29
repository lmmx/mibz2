if arm=='dump':
    before(op,'let heads = ranks.queues.heads.as_ref()?;', 'dump_fixture(&self.open, ranks, work, bits);')
    append(op,(d/'dump.rs').read_text())
else:
    raise ValueError(arm)
