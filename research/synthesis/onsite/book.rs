#![forbid(unsafe_code)]
use super::begin_inline;

#[derive(Default)]
pub(super) struct Book {
    product: Vec<u64>,
    stack: Vec<u64>,
    roots: Vec<u64>,
    tour: Segments,
    #[cfg(audit)]
    bill: Bill,
}

#[cfg(audit)]
#[derive(Default)]
struct Bill {
    literal_roots: usize,
    visits: usize,
    fresh: usize,
    copies: usize,
    copied: usize,
    forced: usize,
    depth: usize,
    hits: usize,
    short: usize,
    long: usize,
    largest: usize,
}

// A cold declaration has two nonzero 16-bit children and high word zero.
// A result has positive length above the position of the first copy.
fn result(start: usize, end: usize) -> u64 {
    ((end - start) as u64) << 32 | start as u64
}

impl Book {
    pub(super) fn receive(&mut self, a: &[u32], slots: &mut Vec<[u8; 16]>, lens: &mut Vec<u8>) {
        self.product.clear();
        self.product.extend(a.iter().map(|&x| x as u64));
        self.roots.clear();
        if cfg!(short) {
            begin_inline(1536, slots, lens);
        } else {
            lens.resize(256, 1);
        }
        #[cfg(audit)]
        {
            self.bill = Bill::default();
        }
    }
    pub(super) fn request(
        &mut self,
        node: u32,
        end: u8,
        slots: &mut Vec<[u8; 16]>,
        lens: &mut Vec<u8>,
    ) -> u32 {
        if node == 0 {
            return u32::from(end);
        }
        let code = lens.len();
        self.roots.push(u64::from(node | (u32::from(end) << 16)));
        if cfg!(short) {
            slots.push([0; 16]);
        }
        lens.push(0);
        code as u32
    }

    // In-order delivery. A pending exit saves the open destination
    // and overwrites the declaration exactly when that interval closes.
    fn force(&mut self, mut id: u32, mut pos: usize, out: &mut [u8]) -> usize {
        debug_assert!(self.stack.is_empty());
        loop {
            if id <= 256 {
                out[pos] = (id - 1) as u8;
                pos += 1;
                #[cfg(audit)]
                {
                    self.bill.fresh += 1;
                }
            } else {
                let v = self.product[(id - 257) as usize];
                let n = (v >> 32) as usize;
                if n == 0 {
                    self.stack.push((u64::from(id) << 32) | pos as u64);
                    self.stack.push(v >> 16);
                    id = v as u16 as u32;
                    #[cfg(audit)]
                    {
                        self.bill.forced += 1;
                        self.bill.depth = self.bill.depth.max(self.stack.len());
                    }
                    continue;
                }
                let x = v as u32 as usize;
                out.copy_within(x..x + n, pos);
                pos += n;
                #[cfg(audit)]
                {
                    self.bill.copies += 1;
                    self.bill.copied += n;
                }
            }
            loop {
                let Some(w) = self.stack.pop() else {
                    return pos;
                };
                if w >> 32 == 0 {
                    id = w as u32;
                    break;
                }
                self.product[((w >> 32) - 257) as usize] = result(w as u32 as usize, pos);
            }
        }
    }

    fn root(&mut self, j: usize, pos: usize, out: &mut [u8]) -> usize {
        let w = self.roots[j];
        let n = (w >> 32) as usize;
        if n > 0 {
            let x = w as u32 as usize;
            out.copy_within(x..x + n, pos);
            #[cfg(audit)]
            {
                self.bill.hits += 1;
                self.bill.copied += n;
                self.bill.short += usize::from(n <= 16);
                self.bill.long += usize::from(n > 16);
            }
            return pos + n;
        }
        let tail = self.force(w as u16 as u32, pos, out);
        out[tail] = (w >> 16) as u8;
        let end = tail + 1;
        self.roots[j] = result(pos, end);
        #[cfg(audit)]
        {
            self.bill.fresh += 1;
            self.bill.largest = self.bill.largest.max(end - pos);
        }
        end
    }

    pub(super) fn render(
        &mut self,
        edges: &mut [u32],
        mark: u32,
        bits: u32,
        n: usize,
        unsupported: bool,
        slots: &mut [[u8; 16]],
        lens: &mut [u8],
        out: &mut Vec<u8>,
    ) -> bool {
        if unsupported
            || self.product.len() + 256 > u16::MAX as usize
            || !self.tour.build(edges, bits, mark, lens.len())
        {
            return false;
        }
        out.resize(n + 16, 0);
        let mut pos = 0;
        // Temporarily move the segment buffers out so the producer can
        // mutate the declarations while iterating over the request order.
        let tour = std::mem::take(&mut self.tour);
        for ids in tour.get() {
            for &id in ids {
                let i = id as usize;
                #[cfg(audit)]
                {
                    self.bill.visits += 1;
                    self.bill.literal_roots += usize::from(i < 256);
                }
                if cfg!(short) {
                    let len = lens[i] as usize;
                    if (1..=16).contains(&len) {
                        out[pos..pos + 16].copy_from_slice(&slots[i]);
                        pos += len;
                    } else {
                        let end = self.root(i - 256, pos, out);
                        if len == 0 {
                            if end - pos <= 16 {
                                slots[i].copy_from_slice(&out[pos..pos + 16]);
                            }
                            lens[i] = (end - pos).min(17) as u8;
                        }
                        pos = end;
                    }
                } else if i < 256 {
                    out[pos] = i as u8;
                    pos += 1;
                } else {
                    pos = self.root(i - 256, pos, out);
                }
            }
        }
        self.tour = tour;
        out.truncate(pos);
        #[cfg(audit)]
        if pos == n {
            let b = &self.bill;
            assert_eq!(n, b.fresh + b.copied + b.literal_roots);
            assert_eq!(b.visits, edges.len());
            assert_eq!(b.visits, self.roots.len() + b.hits + b.literal_roots);
            eprintln!(
                "book {n} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}",
                self.product.len(),
                self.roots.len(),
                b.forced,
                b.visits,
                b.literal_roots,
                b.fresh,
                b.copies,
                b.copied,
                b.hits,
                b.short,
                b.long,
                b.largest,
                b.depth,
                self.tour.advances,
                self.tour.ids.iter().map(Vec::capacity).sum::<usize>() * 2,
                self.product.capacity() * 8,
                self.roots.capacity() * 8,
                self.stack.capacity() * 8
            );
        }
        pos == n
    }
}
