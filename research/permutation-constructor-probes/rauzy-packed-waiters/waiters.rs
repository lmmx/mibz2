// FIFO waiter storage. Detach isolates the old list from reentrant additions.
trait Waiters {
    type Drain;
    fn new(rows: usize) -> Self;
    fn add(&mut self, row: usize, value: u32);
    fn detach(&mut self, row: usize) -> Self::Drain;
    fn pop(&mut self, drain: &mut Self::Drain) -> Option<u32>;
    fn finish(&mut self, drain: Self::Drain);
    fn peak(&self) -> usize;
}

struct Dense {
    rows: Vec<Vec<u32>>,
    bytes: usize,
    peak: usize,
}
impl Waiters for Dense {
    type Drain = (std::vec::IntoIter<u32>, usize);
    fn new(rows: usize) -> Self {
        let rows = vec![Vec::new(); rows];
        let bytes = rows.capacity() * std::mem::size_of::<Vec<u32>>();
        Self {
            rows,
            bytes,
            peak: bytes,
        }
    }
    fn add(&mut self, row: usize, value: u32) {
        let old = self.rows[row].capacity();
        self.rows[row].push(value);
        self.bytes += 4 * (self.rows[row].capacity() - old);
        self.peak = self.peak.max(self.bytes);
    }
    fn detach(&mut self, row: usize) -> Self::Drain {
        let values = std::mem::take(&mut self.rows[row]);
        let capacity = values.capacity();
        (values.into_iter(), capacity)
    }
    fn pop(&mut self, drain: &mut Self::Drain) -> Option<u32> {
        drain.0.next()
    }
    fn finish(&mut self, drain: Self::Drain) {
        self.bytes -= 4 * drain.1;
    }
    fn peak(&self) -> usize {
        self.peak
    }
}

#[derive(Clone, Copy)]
struct Node {
    value: u32,
    next: u32,
}
struct Packed {
    heads: Vec<u32>,
    tails: Vec<u32>,
    nodes: Vec<Node>,
    free: u32,
    peak: usize,
}
impl Waiters for Packed {
    type Drain = u32;
    fn new(rows: usize) -> Self {
        let heads = vec![NONE; rows];
        let tails = vec![NONE; rows];
        let peak = 4 * (heads.capacity() + tails.capacity());
        Self {
            heads,
            tails,
            nodes: Vec::new(),
            free: NONE,
            peak,
        }
    }
    fn add(&mut self, row: usize, value: u32) {
        let id = if self.free == NONE {
            let id = u32::try_from(self.nodes.len()).expect("waiter arena index overflow");
            assert_ne!(id, NONE, "waiter arena sentinel collision");
            self.nodes.push(Node { value, next: NONE });
            id
        } else {
            let id = self.free;
            self.free = self.nodes[id as usize].next;
            self.nodes[id as usize] = Node { value, next: NONE };
            id
        };
        if self.tails[row] == NONE {
            self.heads[row] = id;
        } else {
            self.nodes[self.tails[row] as usize].next = id;
        }
        self.tails[row] = id;
        self.peak = self.peak.max(
            4 * (self.heads.capacity() + self.tails.capacity())
                + std::mem::size_of::<Node>() * self.nodes.capacity(),
        );
    }
    fn detach(&mut self, row: usize) -> Self::Drain {
        self.tails[row] = NONE;
        std::mem::replace(&mut self.heads[row], NONE)
    }
    fn pop(&mut self, drain: &mut Self::Drain) -> Option<u32> {
        if *drain == NONE {
            return None;
        }
        let id = *drain;
        let node = self.nodes[id as usize];
        *drain = node.next;
        self.nodes[id as usize].next = self.free;
        self.free = id;
        Some(node.value)
    }
    fn finish(&mut self, drain: Self::Drain) {
        assert_eq!(drain, NONE);
    }
    fn peak(&self) -> usize {
        self.peak
    }
}
