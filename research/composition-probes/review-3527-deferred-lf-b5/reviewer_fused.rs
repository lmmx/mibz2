
// Reviewer probe (B5 review of #3527): adversarial structured blocks through the
// fused emitter and paged walk against the scalar oracle, mixing long repeat
// runs, rank-1 alternation, arbitrary patch bytes, unsorted or duplicate patches,
// non-injective alphabets and caps near the emitted length.
#[test]
fn reviewer_adversarial() {
    if !supported() {
        return;
    }
    let mut check = Check::default();
    let mut unsorted = 0;
    let mut kinds = std::collections::BTreeMap::new();
    let mut unsorted_oracle_ok = 0;
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    let mut r = move |m: u64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x % m
    };
    for case in 0..240u64 {
        let target = match case % 4 {
            0 => 131072 + r(3 * TILE as u64) as usize,
            1 => TILE * (4 + r(24) as usize) + r(3) as usize,
            2 => 300_000 + r(150_001) as usize,
            _ => r(140_000) as usize,
        };
        let mut b = block(0, 0);
        let mode = r(5);
        while b.syms.bytes.len() < target {
            match r(10) {
                0 => {
                    let long = r(4000) == 0;
                    let d = 1 + r(if long { 21 } else { 3 }) as usize;
                    for _ in 0..d {
                        b.syms.bytes.push(r(2) as u8);
                    }
                }
                2 if mode == 0 => b.syms.bytes.push(2),
                3 => {
                    b.syms.pos256.push(b.syms.bytes.len() as u32);
                    let odd = r(3) == 0;
                    let v = if odd { r(256) as u8 } else { 255 };
                    b.syms.bytes.push(v);
                }
                _ => {
                    let v = 2 + r(if mode == 1 { 4 } else { 254 }) as u8;
                    b.syms.bytes.push(v);
                }
            }
        }
        b.seq_to_unseq = std::array::from_fn(|i| (197 * i + 47) as u8);
        match r(6) {
            0 => {
                let (i, j) = (r(256) as usize, r(256) as usize);
                b.seq_to_unseq[i] = b.seq_to_unseq[j];
            }
            1 => b.seq_to_unseq[1..].fill(3),
            2 if !b.syms.pos256.is_empty() => {
                let k = r(b.syms.pos256.len() as u64) as usize;
                b.syms.pos256.insert(k, b.syms.pos256[k]);
            }
            3 if b.syms.pos256.len() > 2 => b.syms.pos256.swap(0, 1),
            _ => {}
        }
        // Emitted length is unknown up front: try a generous cap, then caps
        // at and just below whatever length the oracle produced.
        b.max_len = 900_000;
        b.orig_ptr = r(target.max(1) as u64) as u32;
        // pos256 comes from the Huffman stage in increasing order. Out-of-order
        // lists are internal faults: require rejection by both, not one kind.
        if b.syms.pos256.windows(2).any(|w| w[0] >= w[1]) {
            unsorted += 1;
            unsorted_oracle_ok += oracle(&b).is_ok() as usize;
            assert!(check.pages.direct(&b).is_err(), "unsorted accepted");
            continue;
        }
        check.compare(&b);
        if let Err(e) = oracle(&b) {
            *kinds.entry(format!("{e:?}")).or_insert(0usize) += 1;
        }
        if let Ok(t) = oracle(&b) {
            let n = t.0.len();
            for cap in [n, n.saturating_sub(1), n.saturating_sub(64)] {
                b.max_len = cap;
                check.compare(&b);
            }
        }
    }
    eprintln!(
        "reviewer: {} cases, {} rejected, {} unsorted ({} accepted by the scalar oracle), {} links, {} raw walk bytes",
        check.cases,
        check.failures,
        unsorted,
        unsorted_oracle_ok,
        check.links,
        check.bytes
    );
    eprintln!("reviewer kinds {kinds:?}");
    assert!(check.links > 10_000_000 && check.failures > 0);
}
