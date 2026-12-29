# Only positioned calls pass a book. Unordered and fallback code never
# consults an alternate key, even if the job is reusing allocations.
shutil.copy(d/'address.rs',src/'open/address.rs')
before(op,'pub(crate) mod interval_rle;','mod address;')
change(op,'''avx2: bool,
    ) -> Option<(Counts, u32, u32)> {
        let (m, n) = (r.m, r.n);''','''avx2: bool,
        address: Option<&mut address::Address>,
    ) -> Option<(Counts, u32, u32)> {
        let (m, n) = (r.m, r.n);''')
change(op,'.construct_ranks(r, ns, &*queues, tape, k.avx2)', '.construct_ranks(r, ns, &*queues, tape, k.avx2, None)',2)
change(op,'&mut lent.words, k.avx2)', '&mut lent.words, k.avx2, Some(&mut plan.address))')
before(op,'''wire_fwd_edges::<CHUNK, STRIDE, _>(
            queues,
            &r.queues.spill,''','''if let Some(a)=address {a.prepare(self,bits);}''')
change(tour,'pub(crate) struct Program {','''pub(crate) struct Program {
    pub(in crate::open) address: super::super::address::Address,''')
change(tour,'self.len = 0;', 'self.len = 0; self.address.active=false;')
change(tour,'Self::edit::<ORDERED, [u8]>(o, n, m, root, bits, queues)?;', 'Self::edit::<ORDERED, [u8]>(o, n, m, root, bits, queues,None)?;')
change(tour,"queues: Option<PrefixQueues<'_, Q>>,", """queues: Option<PrefixQueues<'_, Q>>,
        address:Option<&super::super::address::Address>,""")
change(tour,'edited_length::<ORDERED, Q>(o, n, m, root, bits, queues)','edited_length::<ORDERED, Q>(o, n, m, root, bits, queues,address)')
change(op,'''let end = Program::edit::<true, _>(&mut self.open, n, m, root, bits, Some(queues))?;''','''let end = Program::edit::<true, _>(&mut self.open,n,m,root,bits,Some(queues),plan.address.active.then_some(&plan.address))?;
        plan.address.edited(&mut self.open,m,bits)?;''')
rr=src/'open/interval_rle.rs'
append(rr,'''
#[derive(Clone,Copy)]
struct Archive<'a>{
    plain:&'a [[u8;INLINE]],
    addr:Option<&'a super::address::Address>,
}
impl Archive<'_>{
    #[inline(always)]
    fn literal(&self,code:u32)->bool{
        if self.addr.is_some(){ code&15==1 }else{code<256}
    }
}
impl std::ops::Deref for Archive<'_>{
    type Target=[[u8;INLINE]];
    fn deref(&self)->&Self::Target{self.plain}
}
''')
change(rr,"inline16: &'a [[u8; INLINE]],", "inline16: Archive<'a>,")
change(rr,"inline16: &[[u8; INLINE]],", "inline16: Archive<'_>,",5)
change(rr,"inline: &'a [[u8; INLINE]],","inline: Archive<'a>,")
change(rr,"queues: Option<super::outq::PrefixQueues<'_, Q>>,", """queues: Option<super::outq::PrefixQueues<'_, Q>>,
    addr: Option<&super::address::Address>,""")
change(rr,"let inline16 = &o.inline16[..];","let inline16 = Archive{plain:&o.inline16,addr};")
change(rr,'word_slice(orig_code, &o.lens, &o.inline16, &o.spelling)','word_slice(orig_code, &o.lens, Archive{plain:&o.inline16,addr}, &o.spelling)')
change(rr,'''let i = code as usize;
    let l = lens[i];''','''if let Some(a)=inline16.addr{return a.view(code,spelling);}
    let inline16=inline16.plain;
    let i = code as usize;
    let l = lens[i];''')
change(rr,'let len = if code < 256 {', '''let len = if let Some(a)=inline16.addr {
            a.view(code,spelling).len()
        } else if code < 256 {''')
change(rr,'if e >> self.bits >= 256 {','if !self.inline.literal(e>>self.bits) {',2)
if mode=='export':
    after(op,"plan.address.edited(&mut self.open,m,bits)?;",'eprintln!("admitted,{},{},{},{},{}",m,u8::from(plan.address.active),plan.address.ext.len(),self.open.spelling.len(),plan.address.size());')
    change(op,'dump_fixture(&self.open, ranks, &lent.used[..], bits);','''dump_fixture(&self.open, ranks, &lent.used[..], bits, &plan.address);
        eprintln!("address,{},{},{},{},{},{}", ranks.m, u8::from(plan.address.active), plan.address.small.len(),plan.address.ext.len(), self.open.spelling.len(),plan.address.size());''')
    change(op,'r: &crate::runs::ranks::Ranks, out: &Q, bits: u32) {','''r: &crate::runs::ranks::Ranks, out: &Q, bits: u32,book:&address::Address) {
    let map=book.active.then(||book.inverse(k));
    let decode=|x:u32|map.as_ref().map_or(x,|v|u32::from(v[x as usize]));''')
    change(op,'w!(x.code());','w!(decode(x.code()));')
    change(op,'''for &x in &k.edges[..r.m as usize] {
        w!(x);''','''for &x in &k.edges[..r.m as usize] {
        w!((x&((1<<bits)-1)) | (decode(x>>bits)<<bits));''')
    append(src/'open/address.rs','impl Address {pub(super) fn size(&self)->usize{ self.keys.len()*2 }}')
