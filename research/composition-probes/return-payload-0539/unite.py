# The pending job keeps its own column. Only ranked jobs ever touch it.
# Unchanged front. Spent queues become pages just after edited_length.
before(cont,"    pre: Vec<u8>,","    ranked: Vec<u8>,")
change(cont,'''if b.max_len >= 65_536 {
                if let Some(n) = runs::ranks::try_front(&b, &mut self.ranks, &mut s.rle, k, false) {''','''if b.max_len >= 65_536 && runs::ranks::admits(&b,k) {
                let extent = b.max_len + 16 + 256 * 2 * crate::open::STRIDE;
                if buf.ranked.len() < extent {
                    buf.ranked = crate::demand_zero::try_zeroed(extent)?;
                }
                if let Some(n) = runs::ranks::try_front(&b, &mut self.ranks, &mut buf.ranked, k, false) {''')
change(cont,'''                            &mut s.rle,
                            &mut buf.pre,
                            program,''','''                            &mut buf.ranked,
                            program,''')
change(cont,"return prog.finish(&self.pre, dst, k);",'''let src = if prog.rank_end != 0 {
                    self.ranked.get(..prog.rank_end)?
                } else { &self.pre[..] };
                return prog.finish(src, dst, k);''')
s=op.read_text()
i=s.index("pub(crate) fn try_program_ranks(")
t=s[i:].replace("work: &mut [u8],\n        scratch: &mut Vec<u8>,", "work: &mut Vec<u8>,",1)
l=t.index("let heads = ranks.queues.heads.as_ref()?;")
r=t.index("let captured = plan.capture::<true>",l)
q=t[l:r].replace("outq::PrefixQueues","super::super::outq::PrefixQueues").replace("work[..heads.free_offset(STRIDE)]","scratch[..heads.free_offset(super::super::STRIDE)]")
t=t[:l]+t[r:]
t=t.replace("scratch,\n            Some(queues),","work,\n            Some(ranks),",1)
op.write_text(s[:i]+t)
before(tour,"    pub(crate) len: usize,","    pub(crate) rank_end: usize,")
change(tour,"queues: Option<super::super::outq::PrefixQueues<'_>>,","ranks: Option<&crate::runs::ranks::Ranks>,")
before(tour,"let Some(end) = interval_rle::edited_length",'''let queues = if let Some(ranks) = ranks {
            '''+q+'''    Some(queues)
        } else { None };''')
before(tour,"self.record(&mut o.edges[..m]",'''self.rank_end = if ORDERED {pages * U16_PAGE_BYTES} else {0};''')
change(tour,"let end = scratch.len();","let end = if self.rank_end>0 { self.rank_end } else { scratch.len() };")
if mode=='export':
    change(tour,"self.witness(&o.edges[..m],scratch,root,bits);",'''if let Some(r) = ranks {
        eprintln!("extent,{},{},{},{}", m, r.queues.heads.as_ref()?.free_offset(super::super::STRIDE),self.rank_end,scratch.len());
        self.witness(&o.edges[..m],&scratch[..self.rank_end],root,bits);
    } else {
        self.witness(&o.edges[..m],scratch,root,bits);
    }''')
if arm!='c2':
    # Small strips: retain the uncut tail, preserving table eligibility.
    change(flat,'let positioned = matches!(rank,','let positioned = hdr_words >= 1024 && matches!(rank,')
    change(op,'(nodes + if self.rle_meta.enabled {','(nodes + if self.rle_meta.enabled && 5 * ns >= 1024 {')
    change(op,'if self.rle_meta.enabled {\n                // No prior','if self.rle_meta.enabled && 5 * ns >= 1024 {\n                // No prior')
