// A queue is the increasing sequence of original root ranks reaching a
// context. Keep one span per still unbroken interval of root ranks.
#[derive(Clone, Copy, Default)]
struct Span {
    a: u32,
    b: u32,
    left: u32,
    right: u32,
}
#[derive(Default)]
pub struct Arena {
    v: Vec<Span>,
    pub moves: u32,
}
#[derive(Clone, Copy, Default)]
pub struct Queue {
    l: u32,
    r: u32,
}
impl Arena {
    pub fn clear(&mut self) {
        self.v.clear();
        self.v.push(Span::default());
        self.moves = 0;
    }
    pub fn size(&self) -> usize {
        self.v.len() - 1
    }
    pub fn bytes(&self) -> usize {
        self.v.capacity() * std::mem::size_of::<Span>()
    }
    pub fn new_range(&mut self, a: u32, b: u32) -> Queue {
        assert!(a < b);
        let i = self.v.len() as u32;
        self.v.push(Span {
            a,
            b,
            left: 0,
            right: 0,
        });
        Queue { l: i, r: i }
    }
    #[inline(always)]
    pub fn append(&mut self, q: &mut Queue, t: Queue) {
        if q.l == 0 {
            *q = t;
            return;
        }
        if t.l == 0 {
            return;
        }
        debug_assert!(self.v[q.r as usize].b <= self.v[t.l as usize].a);
        self.v[q.r as usize].right = t.l;
        self.v[t.l as usize].left = q.r;
        q.r = t.r;
    }
    #[inline(always)]
    pub fn from_ends<const END: bool>(&mut self, q: &mut Queue, mut w: u32, dest: &mut Queue) {
        debug_assert!(w > 0);
        let start = if END { q.r } else { q.l };
        loop {
            self.moves += 1;
            let i = if END { q.r } else { q.l };
            debug_assert_ne!(i, 0);
            let x = self.v[i as usize];
            let k = x.b - x.a;
            if w < k {
                // Keep i on the peeled side. The remainder is new.
                if END {
                    self.v[i as usize].a = x.b - w;
                    self.v[i as usize].left = 0;
                    let mut p = Queue { l: i, r: start };
                    self.append(&mut p, *dest);
                    *dest = p;
                    if i == q.l {
                        *q = self.new_range(x.a, x.b - w)
                    } else {
                        let l = self.new_range(x.a, x.b - w);
                        q.r = x.left;
                        self.append(q, l)
                    }
                } else {
                    self.v[i as usize].b = x.a + w;
                    self.v[i as usize].right = 0;
                    self.append(dest, Queue { l: start, r: i });
                    let mut p = self.new_range(x.a + w, x.b);
                    if i != q.r {
                        q.l = x.right;
                        self.append(&mut p, *q)
                    }
                    *q = p;
                }
                break;
            }
            if END {
                q.r = x.left
            } else {
                q.l = x.right
            }
            if w == k {
                if END {
                    self.v[i as usize].left = 0;
                    let mut p = Queue { l: i, r: start };
                    self.append(&mut p, *dest);
                    *dest = p;
                    self.v[q.r as usize].right = 0;
                } else {
                    self.v[i as usize].right = 0;
                    self.append(dest, Queue { l: start, r: i });
                    self.v[q.l as usize].left = 0;
                }
                // The longest contact is still in q in both cases.
                debug_assert!(q.l != 0 && q.r != 0);
                break;
            }
            w -= k;
        }
    }
    pub fn spans(&self, q: Queue, mut f: impl FnMut(u32, u32)) {
        let mut i = q.l;
        while i != 0 {
            let x = self.v[i as usize];
            f(x.a, x.b);
            debug_assert_eq!(i == q.r, x.right == 0);
            i = x.right
        }
    }
}
