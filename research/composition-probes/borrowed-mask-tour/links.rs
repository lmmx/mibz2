// Both orders name the same set of live nodes. The final successor of either
// order and its sentinel's predecessor are unspecified inside the loop. The
// other links retain their ordinary meaning, including both head pointers.
impl<L: Links> FlatSliceElim<'_, '_, L> {
    #[inline(never)]
    fn holes<const BOUND: bool, const MERGE: bool>(&mut self, mut left: u32) -> usize {
        let mut count = 0;
        let a = &mut *self.a;
        if BOUND {
            assert!(a.len() >= 65536 && self.nodes <= 16384);
        }
        let base = |id: u32| ((id & if BOUND { 16383 } else { 65535 }) as usize) * 4;
        let mut x = a[0] & 65535;
        let mut y = a[1] & 65535;
        while left != 0 && !self.tape.failed {
            let i = base(x);
            let j = base(y);
            let aw = a[i + 2];
            let bw = a[j + 2];
            let w = aw.min(bw);
            assert!(w > 0 && w <= left);
            left -= w;
            count += 1;
            if x == y {
                x = a[i] & 65535;
                y = a[j + 1] & 65535;
                continue;
            }
            let joined = self.tape.put(a[i + 3], a[j + 3]);
            // When the displaced node is adjacent, the moved node remains
            // last. Its old next need not be read or repaired in that case.
            if MERGE {
                let side = usize::from(aw > bw);
                let (take, win) = if aw > bw { (y, x) } else { (x, y) };
                let (t, v) = (base(take), base(win));
                let link = a[v + side];
                let p = a[t + side] & 65535;
                let after = link >> 16;
                let before = if aw == bw { link & 65535 } else { win };
                let other = if aw == bw { a[j + 1] & 65535 } else { win };
                let prev = if after == take { take } else { p };
                let nl = base(before) + side;
                a[nl] = (a[nl] & 65535) | (take << 16);
                if after != take {
                    let r = base(after) + side;
                    a[r] = (a[r] & 0xffff0000) | take;
                }
                a[t + side] = before | (after << 16);
                a[t + 3] = joined;
                // A tie retires win, so the resulting zero width is dead.
                a[v + 2] = aw.abs_diff(bw);
                (x, y) = if aw > bw { (other, prev) } else { (prev, other) };
            } else if aw <= bw {
                let link = a[j];
                let p = a[i] & 65535;
                let after = link >> 16;
                let before = if aw == bw {
                    y = a[j + 1] & 65535;
                    link & 65535
                } else {
                    a[j + 2] = bw - aw;
                    y
                };
                a[i] = before | (after << 16);
                a[i + 3] = joined;
                let l = base(before);
                a[l] = (a[l] & 65535) | (x << 16);
                if after != x {
                    let r = base(after);
                    a[r] = (a[r] & 0xffff0000) | x;
                    x = p;
                }
            } else {
                let link = a[i + 1];
                let p = a[j + 1] & 65535;
                let after = link >> 16;
                a[j + 1] = x | (after << 16);
                a[j + 3] = joined;
                a[i + 1] = (link & 65535) | (y << 16);
                a[i + 2] = aw - bw;
                if after != y {
                    let r = base(after) + 1;
                    a[r] = (a[r] & 0xffff0000) | y;
                    y = p;
                }
            }
        }
        a[0] = (a[0] & 0xffff0000) | x;
        a[1] = (a[1] & 0xffff0000) | y;
        a[base(x)] &= 65535;
        a[base(y) + 1] &= 65535;
        count
    }
}
