assert arm in ('fj0','fj1')
# Preserve F1. J0 has a second pool of the identical initialized type.
arm_j=arm
arm='f1'
exec((d/'after_frames.py').read_text())
arm=arm_j
shared=arm=='fj1'
bank='links' if shared else 'columns'
change(src/'open/out_tail_tour.rs','pub(super) fn edges_as_bytes_mut(edges:', 'pub(crate) fn edges_as_bytes_mut(edges:')
bl=src/'block.rs'
change(bl,'pub(crate) struct SymBuf {\n    pub(crate) bytes: Vec<u8>,',"""pub(crate) struct Contents<'a> {
    pub(crate) bytes: Column<'a>,""")
change(bl,'pub(crate) struct CompactSymbols {',"""pub(crate) struct CompactSymbols<'a> {""")
change(bl,'pub(crate) syms: SymBuf,',"""pub(crate) syms: Contents<'a>,""")
change(bl,'    Block(CompactSymbols),',"""    Block(CompactSymbols<'static>),""")
for action in ['self.bytes.clear()', 'self.bytes.extend_from_slice(chunk)', 'out.bytes.pop()', 'syms.bytes.reserve(MAX_SYMS)']:
    change(bl,action,action.replace('.bytes.','.bytes.owned().'))
append(bl,(d/'symbols.rs').read_text())
for p in ('parallel.rs','pooled.rs','stream.rs','runs/ranks.rs','runs/split16.rs'):
    f=src/p
    s=f.read_text()
    for tag in ('symbols: CompactSymbols,','symbols: block::CompactSymbols,','-> CompactSymbols {','-> block::CompactSymbols {'):
        s=s.replace(tag,tag.replace('CompactSymbols',"CompactSymbols<'static>"))
    f.write_text(s)
if not shared:
    after(cont,'    links: Mutex<Vec<Vec<u32>>>,','    columns: Mutex<Vec<Vec<u32>>>,')
    after(cont,'            links: Mutex::default(),','            columns: Mutex::default(),')
after(cont,'    syms: SymBuf,','    bank: Vec<u32>,')
change(cont,'borrow(&self.symbols, &mut syms.bytes);','borrow(&self.symbols, syms.bytes.owned());')
s=cont.read_text()
i=s.index('    /// Once the front has queued')
j=s.index('    /// Before the front queues',i)
s=s[:i]+s[j:]
cont.write_text(s)
change(cont,'give(&shelf.symbols, &mut self.syms.bytes);','''give(&shelf.symbols, self.syms.bytes.owned());
        give(&shelf.BANK,&mut self.bank);'''.replace('BANK',bank))
change(cont,'let mut read = |mut syms: SymBuf| {','let read = |mut syms: SymBuf, scan:&mut ScanScratch| {')
change(cont,'block::read_item_compact_with_scratch(&mut br, level, syms, &mut self.scan).ok()?', 'block::read_item_compact_with_scratch(&mut br, level, syms, scan).ok()?')
change(cont,'let (mut b, mut br) = read(mem::take(&mut self.syms))?;', '''let initial=!shelf.refused.load(Relaxed);
        let (mut b,mut br)=if initial {
            borrow(&shelf.BANK,&mut self.bank);
            if self.bank.len()<(1<<18) {
                self.bank=vec![0u32;1<<18];
            }
            let mut br=Bits::at(item_window(data,bit),bit);
            let raw=crate::open::out_tail_tour::edges_as_bytes_mut(&mut self.bank);
            let first=block::read_in_words(&mut br,level,raw,mem::take(&mut self.syms.pos256),&mut self.scan)?;
            if br.overran(){return None;}
            (first,br)
        }else{
            read(mem::take(&mut self.syms),&mut self.scan)?
        };'''.replace('BANK',bank))
change(cont,'let away = shelf.queued(&mut b.syms);','''let away=initial && !shelf.refused.load(Relaxed);
                        if away{
                            b=b.retire();
                            TRANSFER
                        }'''.replace('TRANSFER','''let links=s.inverse.links();
                            assert_eq!(links.capacity(),0);
                            *links=mem::take(&mut self.bank);''' if shared else '''give(&shelf.columns,&mut self.bank);'''))
change(cont,'self.syms = b.syms;', 'self.syms = b.syms.retire();',3)
change(cont,'(b, br) = read(mem::take(&mut b.syms))?;', '(b,br)=read(b.syms.retire(),&mut self.scan)?;')
if mode=='export':
    before(cont,'b=b.retire();','''eprintln!("column,{},{},{},{}",n,b.syms.bytes.len(),self.ranks.m,self.ranks.strips.len()/3);''')
change(src/'parallel.rs','type Job = (u64, u64, CompactSymbols);',"""type Job = (u64, u64, CompactSymbols<'static>);""")
change(lib,'b: &mut block::CompactSymbols,',"""b: &mut block::CompactSymbols<'static>,""",2)
# Test constructors must explicitly convert from a Vec byte fixture.
# No test or assertion is removed.
change(src/'mtf.rs','bytes: vec![2, 255, 3, 255],','bytes: vec![2, 255, 3, 255].into(),')
change(src/'runs/ranks.rs','''syms: SymBuf {
                bytes,
                pos256:''','''syms: SymBuf {
                bytes: bytes.into(),
                pos256:''')
change(src/'runs/ranks.rs','b.syms.bytes.extend(vec![0; digits]);','b.syms.bytes.owned().extend(vec![0; digits]);')
change(src/'runs/ranks.rs','b.syms.bytes.clear();','b.syms.bytes.owned().clear();')
