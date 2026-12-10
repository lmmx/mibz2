// Appended to the private copy of src/open.rs. No decoder methods are edited.
// A non-inlined boundary keeps the inclusive construction and walk disjoint.
#[inline(never)]
fn price_open_build(k: &mut Kernel, r: &[u16], n: usize, p: u32, out: &mut Vec<u8>) -> (usize,u32,u32) {
    let cap = OpenCells::cap(r.len(), n, p).unwrap();
    if cap.m != u32::MAX && !crate::cells::lazy_counts_admit(r.len(),n) {
        assert!(within_cap(r,p,LIMIT,cap));
    }
    let (s,mark,bits) = k.construct_and_record::<true, true>(
        r, records_injective(r), n as u32, p, LIMIT, cap, out
    ).unwrap();
    (s.retained, mark, bits)
}

#[inline(never)]
fn price_open_walk(k: &mut Kernel, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {
    k.walk(n,m,mark,bits,out);
}

// Outside both profiles. Replay the four-lane source schedule against the
// restored edges for logical address counts. All test inputs are one cycle.
struct OpenTrace<'a> {
    k: &'a Kernel,
    m: usize,
    bits: u32,
    anchors: [usize;16],
    next: usize,
    visits: usize,
    rejected: usize,
    probes: usize,
    long: usize,
    long_bytes: usize,
    long_repeat: usize,
    bytes: usize,
}
#[derive(Default)]
struct OpenSlot { j:usize, off:usize }
impl OpenTrace<'_> {
    fn emit(&mut self, lane: &mut OpenSlot, start: bool) {
        let edge = self.k.edges[lane.j];
        lane.j = (edge & ((1<<self.bits)-1)) as usize;
        let code = (edge >> self.bits) as usize;
        let len = self.k.lens[code];
        let n = if len==LONG {
            let w = long_word(&self.k.inline16[code], &self.k.spelling);
            self.long += 1;
            self.long_bytes += w.len();
            // run() reads the descriptor to test for fit. spill_word()
            // obtains it again when the long slice crosses a slab.
            self.long_repeat += usize::from(!start && lane.off+w.len()>4096);
            w.len()
        } else { len as usize };
        let spill = if len==LONG {
            start || lane.off+n>4096
        } else { lane.off>4096-INLINE };
        lane.off += n;
        if spill { lane.off %= 4096; }
        self.visits += 1;
        self.bytes += n;
    }
    fn hit(&mut self, lane: &OpenSlot) -> bool {
        self.probes += 1;
        self.anchors.contains(&lane.j)
    }
    fn start(&mut self,lane:&mut OpenSlot) -> bool {
        while self.next < 16 {
            lane.j = self.anchors[self.next];
            self.next += 1;
            lane.off=0;
            self.emit(lane,true);
            if !self.hit(lane) { return true; }
        }
        false
    }
    fn run(&mut self) {
        let mut lanes = Vec::with_capacity(4);
        for _ in 0..4 {
            let mut v = OpenSlot::default();
            if self.start(&mut v) { lanes.push(v); }
        }
        while !lanes.is_empty() {
            let h = lanes.iter().position(|l|self.anchors.contains(&l.j));
            if h.is_none() {
                assert!(self.visits+lanes.len()<=self.m);
                for l in &mut lanes { self.emit(l,false); }
                continue
            }
            self.rejected += if self.m-self.visits<lanes.len() { h.unwrap()+1 } else {lanes.len()};
            let mut i=0;
            while i<lanes.len() {
                if self.hit(&lanes[i]) && !self.start(&mut lanes[i]) { lanes.swap_remove(i); }
                else {i+=1;}
            }
        }
        assert_eq!(self.visits,self.m);
    }
}

pub fn price_open_column(r:&[u16], n:usize, p:u32, path:&str) {
    let mut k = Kernel::default();
    let mut out = Vec::new();
    let (m,mark,bits) = price_open_build(&mut k,r,n,p,&mut out);
    assert!(k.predecessor.is_none() && lanes::fits(!k.extra.is_empty(),k.lens.len(),m as u32,bits));
    price_open_walk(&mut k,n,m,mark,bits,&mut out);
    let mut trace=OpenTrace { k:&k,m,bits,anchors:std::array::from_fn(|i|(mark as usize + i*m/16)%m),
             next:0,visits:0,rejected:0,probes:0,long:0,long_bytes:0,long_repeat:0,bytes:0 };
    trace.run();
    assert_eq!(trace.bytes,n);
    assert_eq!(out.len(),n);
    std::fs::write(path,&out).unwrap();
    let counters=[r.len(),m,trace.rejected,trace.probes,trace.long,trace.long_bytes,trace.long_repeat,
                  k.lens.len(),k.spelling.len(),out.capacity()];
    drop(k);
    drop(out);
    println!("{counters:?}");
}
