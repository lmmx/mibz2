// Trusted BG diagnostic arrays, written by quill.hpp. Bounds-checked
// loads. These files do not replace compressed input in a reader.
use crate::cursor::Cursor;
use crate::tape::Tape;
fn take(buf: &mut &[u8]) -> u32 {
    let (a, b) = buf.split_at(4);
    *buf = b;
    u32::from_le_bytes(a.try_into().unwrap())
}
fn book(buf: &mut &[u8], index: usize, n: usize) -> (Tape, Cursor) {
    assert_eq!(take(buf) as usize, index);
    assert_eq!(take(buf) as usize, n);
    let nr = take(buf) as usize;
    let commands = take(buf) as usize;
    let events = take(buf) as usize;
    let (seed, rest) = buf.split_at(nr);
    *buf = rest;
    let t = Tape {
        n,
        pool: seed.to_vec(),
        ops: (0..commands).map(|_| take(buf)).collect(),
        ..Tape::default()
    };
    let c = Cursor {
        stops: (0..events).map(|_| (take(buf), take(buf))).collect(),
    };
    (t, c)
}
#[derive(Clone)]
pub struct Item {
    pub t: Tape,
    pub c: Cursor,
    pub p: [(Tape, Cursor); 6],
    pub crc: u32,
    pub end: Option<u32>,
}
impl Item {
    pub fn get(&self, mode: usize) -> (&Tape, &Cursor) {
        if mode == 0 {
            (&self.t, &self.c)
        } else {
            let (t, c) = &self.p[mode - 1];
            (t, c)
        }
    }
}
pub fn prepare(data: &[u8], programs: &[u8]) -> Vec<Item> {
    let (mut items, mut ends) = (vec![], vec![]);
    let cnt = std::cell::Cell::new(0);
    let mut f = programs;
    crate::lap::scan(
        data,
        |b| {
            let l = crate::lap::Lap::new(b);
            let mut t = Tape::from(&l, 2, b.crc);
            let mut c = Cursor::attach(&mut t, &Cursor::classify(&l.bytes));
            t.pool.shrink_to_fit();
            t.ops.shrink_to_fit();
            c.stops.shrink_to_fit();
            let p = std::array::from_fn(|i| book(&mut f, i + 1, t.n));
            items.push(Item {
                t,
                c,
                p,
                crc: b.crc,
                end: None,
            });
            cnt.set(cnt.get() + 1);
        },
        |e| ends.push((cnt.get(), e)),
    );
    assert!(f.is_empty());
    for (n, e) in ends {
        items[n - 1].end = Some(e);
    }
    for mode in 0..7 {
        let (mut ops, mut pool, mut stop, mut reserved) = (0, 0, 0, 0);
        for item in &items {
            let (t, c) = item.get(mode);
            pool += t.pool.len();
            ops += t.ops.len();
            stop += c.stops.len();
            reserved += t.pool.capacity() + 4 * t.ops.capacity() + 8 * c.stops.capacity();
            assert_eq!(c.stops.len(), item.c.stops.len());
        }
        assert_eq!(stop, 12029);
        eprintln!(
            "mode {mode} pool {pool} ops {ops} stops {stop} B {} capacity {reserved}",
            pool + 4 * ops + 8 * stop
        );
    }
    eprintln!(
        "mixed header {} x {}",
        std::mem::size_of::<Item>(),
        items.len()
    );
    let len = items.len();
    for _ in 1..4 {
        items.extend_from_within(..len);
    }
    items
}
