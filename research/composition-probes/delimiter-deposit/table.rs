// One descriptor for each possible set of literal delimiters in 8
// symbols. PEXT extracts the literal bytes. PDEP turns the bits up
// to and including each delimiter into one little-endian byte.
#[derive(Clone, Copy, Default)]
struct Group {
    ranks: u64,
    sizes: u64,
    first: u8,
    last: u8,
    pop: u8,
}

const fn groups() -> [Group; 256] {
    let empty = Group {
        ranks: 0,
        sizes: 0,
        first: 0,
        last: 0,
        pop: 0,
    };
    let mut all = [empty; 256];
    let mut m = 1;
    while m < 256 {
        let mut t = empty;
        let mut k = 0;
        while k < 8 {
            if (m >> k) & 1 == 1 {
                if t.pop == 0 {
                    t.first = k + 1;
                }
                t.ranks |= 255u64 << (8 * k);
                let span = k + 1 - t.last;
                t.sizes |= ((1u64 << span) - 1) << (8 * t.pop);
                t.pop += 1;
                t.last = k + 1;
            }
            k += 1;
        }
        all[m] = t;
        m += 1;
    }
    all
}

static GROUPS: [Group; 256] = groups();
