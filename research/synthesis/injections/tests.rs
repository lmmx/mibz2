// Standalone forcing test. Preserve the representation in archived Open.
const INLINE: usize = 16;
const LONG: u8 = 255;
fn long_word<'a>(slot: &[u8; INLINE], spelling: &'a [u8]) -> &'a [u8] {
    let start = u32::from_le_bytes(slot[..4].try_into().unwrap()) as usize;
    let end = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
    &spelling[start..end]
}
mod order;
fn main() {
    let mut seed = 982203u32;
    let mut draw = |n: usize| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (u64::from(seed) * n as u64 >> 32) as usize
    };
    let mut store = order::Store::default();
    let mut out = vec![];
    let mut counts = [0usize; 4];
    let mut breaks = 0;
    for b in [16, 17, 18, 19, 20] {
        let ids = 1 << (31 - b);
        let mut spell = vec![];
        let mut len = vec![];
        let mut entry = vec![];
        for i in 0..ids {
            let mut w = [i as u8; INLINE];
            let k = if i < 256 { 1 } else { (i - 256) % 21 };
            if k > INLINE {
                let start = spell.len();
                w[..4].copy_from_slice(&(start as u32).to_le_bytes());
                for _ in 0..k {
                    spell.push(draw(256) as u8)
                }
                w[4..8].copy_from_slice(&(spell.len() as u32).to_le_bytes());
                len.push(LONG);
            } else {
                len.push(k as u8);
            }
            entry.push(w);
        }
        for sample in 0..30 {
            let m = if sample <= 4 {
                65536 - sample
            } else if sample <= 9 {
                65536
            } else {
                (1 << (b - 1)) + 1 + draw((1 << (b - 1)) - 1)
            };
            let mark = draw(m);
            let mut rows: Vec<_> = (0..m).map(|i| (mark + i) % m).collect();
            match sample % 5 {
                0 => {
                    // Very short first 15 segments.
                    for i in 1..16 {
                        rows.swap(i, i * m / 16);
                    }
                }
                1 => rows[1..].reverse(),
                2 => {}
                _ => {
                    for i in (2..m).rev() {
                        rows.swap(i, 1 + draw(i))
                    }
                }
            }
            let mut edges = vec![0; m];
            let mut want = vec![];
            for (t, &r) in rows.iter().enumerate() {
                let id = if t % 53 == 13 {
                    ids - 1
                } else if t % 101 == 0 {
                    256
                } else if (t % 4) == sample % 4 && draw(10) < 6 {
                    draw(ids)
                } else {
                    draw(256)
                };
                if id < 256 {
                    counts[0] += 1
                } else if len[id] == 0 {
                    counts[1] += 1
                } else if len[id] == LONG {
                    counts[2] += 1
                } else {
                    counts[3] += 1
                }
                edges[r] = (id as u32) << b | rows[(t + 1) % m] as u32;
                if len[id] == LONG {
                    want.extend_from_slice(long_word(&entry[id], &spell))
                } else {
                    want.extend_from_slice(&entry[id][..len[id] as usize])
                };
            }
            let mut bad = edges.clone();
            bad[mark] = (bad[mark] >> b) << b | mark as u32;
            let mut run = |e: &mut [u32], n| {
                let snap = e.to_vec();
                out.fill(0x5a);
                let yes = order::project(
                    e,
                    &spell,
                    &entry,
                    &len,
                    n,
                    mark as u32,
                    b,
                    &mut store,
                    &mut out,
                )
                .is_some();
                assert_eq!(&snap, e);
                if yes {
                    assert_eq!(out, want)
                }
                yes
            };
            assert!(run(&mut edges, want.len()));
            assert!(!run(&mut edges, want.len() + 1));
            assert!(!run(&mut edges, want.len() - 1));
            assert!(!run(&mut bad, want.len()));
            breaks += 1;
        }
    }
    println!(
        "{breaks} single circuits, {breaks} invalid, {} length mismatches",
        2 * breaks
    );
    println!(
        "literal {} empty {} long {} inline {}",
        counts[0], counts[1], counts[2], counts[3]
    );
}
