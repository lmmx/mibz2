# No harness undo, no extra call boundary in the full test.
addr=src/'open/address.rs'
s=addr.read_text()
s=s[:s.index('    #[inline(never)]\n    pub(super) fn rollback')]+'}\n'+(s[s.index('impl Address {pub(super) fn size'):] if mode=='export' else '')
if mode!='export': s=s[:s.index('    // Harness-only')]+'}\n'
addr.write_text(s)
# A failed admitted block can be followed by an ordinary capture in
# the same job, without reset. That path ALWAYS carries ordinary keys.
before(tour,'let end = Self::edit::<ORDERED, [u8]>(o, n, m, root, bits, queues,None)?;', 'self.address.active=false;')
append(tour,(d/'address_emit.rs').read_text())
s=tour.read_text()
i=s.index('                    #[cfg(feature = "spell-inline-long")]',s.index("fn emit_pages<'s>"))
j=s.index('                    if d - at >= TILE',i)
s=s[:i]+'''                    if self.address.active {
                        d+=self.direct_addresses(raw,dst.get_mut(d..)?)?;
                    } else {
'''+s[i:j]+'''                    }
'''+s[j:]
tour.write_text(s)
if mode in ('probe','export'):
    append(addr,'''impl Address{
        pub(super) fn check(&self, slots:&[[u8;16]], widths:&[u8], long:&[u8])->Vec<u16>{
            if !self.active{return (0..slots.len() as u16).collect();}
            assert_eq!(self.keys.len(),widths.len());assert_eq!(slots.len(),widths.len());
            let mut rev=vec![u16::MAX;16384];
            for (i,&k) in self.keys.iter().enumerate(){
                let old=if widths[i]==LONG{super::long_word(&slots[i],long)}else{&slots[i][..widths[i] as usize]};
                assert_eq!(std::mem::replace(&mut rev[k as usize],i as u16),u16::MAX);
                assert!(old==self.view(u32::from(k),long));
            }
            rev
        }
    }''')
    before(tour,'let mut f=[0usize;9];','let map=self.address.check(&self.slots,&self.widths,&self.long);')
    change(tour,'let c=(edge>>bits) as usize;','let c=map[(edge>>bits) as usize] as usize;')
if mode=='export':
    before(tour,'for &v in links {','let map=self.address.check(&self.slots,&self.widths,&self.long);')
    change(tour,'''for &v in links {
            w!(v);''','''for &v in links {
            w!((v&((1<<bits)-1)) | (u32::from(map[(v>>bits) as usize])<<bits));''')
    for source in ('&frames[p as usize][..count*2]','&scratch[start..start + count * 2]'):
        change(tour,'b.extend_from_slice('+source+');','''for v in ('''+source+''').chunks_exact(2){
            let i=usize::from(u16::from_le_bytes(v.try_into().unwrap()));
            let old=map[i];
            assert_ne!(old,u16::MAX);
            b.extend_from_slice(&old.to_le_bytes());
        }''')
