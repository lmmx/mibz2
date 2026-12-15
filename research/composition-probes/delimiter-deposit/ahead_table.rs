// Each set bit begins an output record. All but the last terminate
// inside this group. Give the last byte all eight low bits and patch
// its two high bytes from the same lookahead, even when both are zero.
#[derive(Clone, Copy)]
struct Start {
    ranks: u64,
    sizes: u64,
    first: u8,
    last: u8,
    patch: u8,
    pop: u8,
}

const fn descriptors() -> [Start; 256] {
    let empty = Start {
        ranks: 0,
        sizes: 0,
        first: 0,
        last: 0,
        patch: 0,
        pop: 0,
    };
    let mut a = [empty; 256];
    let mut m = 1;
    while m < 256 {
        let mut g = empty;
        let mut i = 0;
        while i < 8 {
            if (m >> i) & 1 != 0 {
                if g.pop == 0 {
                    g.first = i + 1;
                } else {
                    g.sizes |= ((1u64 << (i + 1 - g.last)) - 1) << (8 * (g.pop - 1));
                }
                g.last = i + 1;
                g.ranks |= 255u64 << (8 * i);
                g.pop += 1;
            }
            i += 1;
        }
        g.sizes |= 255u64 << (8 * (g.pop - 1));
        g.patch = 4 * (g.pop - 1) + 2;
        a[m] = g;
        m += 1;
    }
    a
}

static AHEAD: [Start; 256] = descriptors();
