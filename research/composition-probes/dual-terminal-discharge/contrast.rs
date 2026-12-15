// Separate, preformed-strip diagnostic. Run all variants on the same
// queues with the same scratch lifetime before the real reader proceeds.
thread_local! {
    static CLK: std::cell::Cell<[u64;4]> = const {std::cell::Cell::new([0;4])};
    static IDX: std::cell::Cell<usize> = const {std::cell::Cell::new(0)};
}
fn parts(a:std::time::Instant,b:std::time::Instant,c:std::time::Instant,d:std::time::Instant) {
    let now=std::time::Instant::now();
    CLK.with(|at|at.set([(b-a).as_nanos() as u64,(c-b).as_nanos() as u64,
        (d-c).as_nanos() as u64,(now-d).as_nanos() as u64]));
}
impl Kernel {
    #[inline(never)]
    fn contrast(&mut self, ns:usize,n:u32,m:u32,thin:&[u32;256],heads:&outq::Heads, out:&mut [u8]){
        let id=IDX.with(|i|{let t=i.get();i.set(t+1);t});
        let mut rnd=0x59032455674103_u64^(id as u64+7);
        let h=self.edges[..4*ns].to_vec();
        let bits=(u32::BITS-(m-1).leading_zeros()).max(1);
        let mut order=std::array::from_fn::<_,N_ARMS,_>(|x|x);
        let mut buf=Vec::new();
        let mut expected=Vec::new();
        let mut round=0;
        let (queue,tail)=out.split_at_mut(heads.free_offset(outq::STRIDE));
        while round<=9 {
            if round!=0 {
                for i in (1..N_ARMS).rev(){
                    rnd^=rnd<<13; rnd^=rnd>>7; rnd^=rnd<<17;
                    order.swap(i,(rnd as usize)%(i+1));
                }
            }
            for &arm in &order {
                let stats=&mut Counts{n:n as usize,retained:m as usize,..Counts::default()};
                self.edges[..4*ns].copy_from_slice(&h);
                let t=std::time::Instant::now();
                self.bands.clear();
                self.spelling.clear();
                self.spelling.reserve_exact(48*1024);
                if arm<2 {
                    let cursors=self.paired(arm,ns,n,thin,stats,tail).unwrap();
                    let wide=self.lens.len()-1>(u32::MAX>>bits) as usize;
                    assert!(!wide&&lanes::fits(false,self.lens.len(),m,bits));
                    self.extra.clear();
                    self.predecessor=None;
                    wire_fwd_edges::<{outq::CHUNK},{outq::STRIDE}>(queue,&self.spill,heads,
                        &self.bands,&cursors,bits,wide,&mut self.edges,&mut self.extra);
                }else{
                    match arm{
                        // CASES
                        _=>unreachable!(),
                    }.unwrap();
                }
                let tm=t.elapsed().as_nanos();
                std::hint::black_box(&self);
                let slots=CLK.with(|s|s.get());
                buf.push((round,arm,tm,slots));
                if round==0{
                    let mut repr=Vec::new();
                    for &e in &self.edges[..m as usize]{
                        let code=(e>>bits) as usize;
                        let slot=&self.inline16[code];
                        let bytes=if self.lens[code]==LONG {long_word(slot,&self.spelling)}
                                else {&slot[..self.lens[code] as usize]};
                        repr.extend((e&((1<<bits)-1)).to_le_bytes());
                        repr.extend((bytes.len() as u32).to_le_bytes());
                        repr.extend(bytes);
                    }
                    if arm==0{expected=repr;}else{assert!(expected==repr,"block {id} arm {arm}");}
                }
            }
            round+=1;
        }
        for (r,arm,t,[a,b,c,d]) in buf {
            println!("{id} {r} {arm} {t} {a} {b} {c} {d}");
        }
        self.edges[..4*ns].copy_from_slice(&h);
        self.bands.clear();
        self.spelling.clear();
    }
}
