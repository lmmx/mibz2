// Verification build only. Materialize valid page layouts at each boundary,
// then check canaries, scalar and stock restricted dispatch and refusal.
fn synthetic(lengths: &[usize], align: usize, k: Kernels) {
    let mut p = Program::default();
    for i in 0..256 {
        let mut slot = [0; 16];
        slot[0] = i as u8;
        p.slots.push(slot);
        p.widths.push(1);
    }
    let pages = lengths.len().div_ceil(PAGE_CODES);
    let mut tape = vec![0xee; pages * U16_PAGE_BYTES + align];
    let mut want = Vec::new();
    for (i, &n) in lengths.iter().enumerate() {
        let byte = |j: usize| (i * 241 + j * 67 + align * 13) as u8;
        let slot = if n <= INLINE {
            let mut s = [0xbb; INLINE];
            for (j, x) in s[..n].iter_mut().enumerate() {
                *x = byte(j);
            }
            p.widths.push(n as u8);
            s
        } else {
            let start = p.long.len();
            p.long.extend((0..n).map(byte));
            p.widths.push(LONG);
            crate::open::long_slot(start as u32, p.long.len() as u32)
        };
        want.extend((0..n).map(byte));
        p.slots.push(slot);
    }
    let (first, packed, ids) = crate::open::sq_layout::synthetic(&mut p.slots, &mut p.widths);
    p.sq_first = first;
    p.sq_packed = packed;
    for i in 0..lengths.len() {
        let off =
            page_start(tape.len(), (i / PAGE_CODES) as u16, U16_PAGE_BYTES) + 2 * (i % PAGE_CODES);
        tape[off..off + 2].copy_from_slice(&ids[i + 256].to_le_bytes());
    }
    p.len = want.len();
    p.arena.next_page = (1..=pages as u16).collect();
    p.segments.push((
        0,
        (pages - 1) as u16,
        ((lengths.len() - 1) % PAGE_CODES + 1) as u16,
    ));
    let stored = !crate::crc::update_bytewise(!0, &want);
    let mut stock = vec![0xa9; p.len];
    assert_eq!(p.emit(&tape, &mut stock, k), Some(stored));
    assert_eq!(stock, want);
    p.sq_ready = prepare(&mut p, k);
    assert_eq!(
        p.sq_ready,
        first != 0 && lengths.iter().all(|&n| n <= MAX_WORD)
    );
    if p.sq_ready {
        for (&id, &n) in ids[256..].iter().zip(lengths) {
            if n <= 16 {
                assert_eq!(id as usize >> 9, n);
            } else {
                assert!(id as usize >= crate::open::sq_layout::SLOTS);
            }
        }
    }
    for kernel in [
        k,
        Kernels::scalar(),
        k.restrict(false, true),
        k.restrict(true, false),
    ] {
        let mut guard = vec![0xab; align + want.len() + 129];
        let out = &mut guard[align..align + want.len()];
        assert_eq!(p.finish(&tape, out, kernel), Some(stored));
        assert!(out == want);
        assert!(guard[..align].iter().all(|&x| x == 0xab));
        assert!(guard[align + want.len()..].iter().all(|&x| x == 0xab));
        if !want.is_empty() {
            assert_eq!(p.finish(&tape, &mut stock[1..], kernel), None);
        }
        stock.push(0);
        assert_eq!(p.finish(&tape, &mut stock, kernel), None);
        stock.pop();
    }
}

pub(crate) fn sq_edges() {
    let k = Kernels::detect();
    assert!(k.avx2() && k.clmul());
    let values = [
        0,
        1,
        2,
        3,
        4,
        5,
        6,
        7,
        8,
        9,
        10,
        11,
        12,
        13,
        14,
        15,
        16,
        17,
        18,
        31,
        32,
        33,
        47,
        48,
        49,
        63,
        64,
        65,
        66,
        95,
        96,
        97,
        127,
        128,
        129,
        130,
        191,
        192,
        193,
        255,
        256,
        257,
        385,
        513,
        1025,
        4095,
        4096,
        4097,
        MAX_WORD,
        MAX_WORD + 1,
    ];
    for (i, &n) in values.iter().enumerate() {
        synthetic(&[n], i, k);
        synthetic(&[n, 0, 1, 0, 16, 0, 17, 0, 128, n, 0], i, k);
    }
    for align in 0..64 {
        let mut sizes = vec![0; 780 + align];
        for i in 0..sizes.len() {
            sizes[i] = values[(align * 7 + 11 * i) % (values.len() - 2)];
        }
        synthetic(&sizes, align, k);
        synthetic(
            &[MAX_WORD, HEAD + 1, 0, 1, 15, 17, 0, HEAD + 1, MAX_WORD],
            align,
            k,
        );
    }
    for &n in &[255, 256, 257, 511, 512, 513, MAX_MARKS, MAX_MARKS + 1] {
        synthetic(&vec![HEAD + 1; n], n % 64, k);
    }
    // Fill as many just-over-threshold words as will fit before one page,
    // then add a final full page. Padding uses width-zero edited symbols.
    let before = (TILE - 1) / (HEAD + 1);
    let mut burst = vec![0; (PAGE_CODES - before % PAGE_CODES) % PAGE_CODES];
    burst.extend(vec![HEAD + 1; before + PAGE_CODES]);
    synthetic(&burst, 13, k);
    // Deliberate per-class overflow stays on the ordinary fallback.
    // Exercise every exception position in a certified group too.
    let mut more = 0;
    for lane in 0..8 {
        for n in [17, 64, 127, 128, 129, 192, 193, MAX_WORD] {
            let mut mix = vec![16; lane];
            mix.push(n);
            mix.extend([0, 1, 2, 3, 4, 5, 6, 7]);
            mix.extend([MAX_WORD; 5]);
            synthetic(&mix, lane * 7, k);
            more += 1;
        }
    }
    for total in [65535, 65536, 65663, 65664, 65665, 69759, 69760, 69761] {
        let mut mix = vec![16; 15];
        mix.extend([128, 129, 1, 2, 3, 4, 5, 6, 7]);
        let left = total - mix.iter().sum::<usize>();
        mix.extend(vec![MAX_WORD; left / MAX_WORD]);
        mix.push(left % MAX_WORD);
        synthetic(&mix, total % 64, k);
        more += 1;
    }
    // Clamped view at its last permissible entry with 255 shorts.
    for n in [17, 128, 129, 144, 145] {
        let mut mix = vec![MAX_WORD; 5];
        mix.extend(vec![0; 251]);
        for _ in 0..15 {
            mix.extend(1..=16);
        }
        mix.extend(vec![16; 15]);
        mix.push(n);
        let used = mix[256..].iter().sum::<usize>();
        mix.push(4096 + HEAD - used);
        synthetic(&mix, n % 64, k);
        more += 1;
    }
    // Every seam, including the all-zero mask and empty ordinary gaps.
    for r in 0..64 {
        let mut mix = vec![129, 193];
        mix.extend(vec![1; r]);
        mix.push(255);
        mix.extend(vec![1; 63 - r]);
        mix.extend([MAX_WORD; 5]);
        synthetic(&mix, r, k);
        more += 1;
    }
    for lane in 0..8 {
        for &width in &[1, 8, 9, 15, 16] {
            let mut mix = vec![width; 256 * 3 + lane];
            mix.extend([129, 0, 1, 2, 16, 17]);
            mix.extend([MAX_WORD; 5]);
            synthetic(&mix, lane * 7, k);
            more += 1;
        }
    }
    for &width in &[1, 2, 7, 8, 9, 15, 16] {
        let mut mix = vec![width; 1030];
        mix.extend([
            17, 65, 129, MAX_WORD, MAX_WORD, MAX_WORD, MAX_WORD, MAX_WORD,
        ]);
        synthetic(&mix, width, k);
        more += 1;
    }
    for total in [
        270,
        271,
        272,
        4110,
        4111,
        4112,
        65550,
        65551,
        65552,
        65536 * 2,
    ] {
        let mut mix = vec![16; total / 16];
        mix.push(total % 16);
        synthetic(&mix, total % 64, k);
        more += 1;
    }
    for rem in 0..=16 {
        let mut mix = Vec::new();
        for _ in 0..16 {
            mix.extend(0..=16);
        }
        mix.extend([MAX_WORD; 5]);
        mix.extend(vec![rem; 16]);
        synthetic(&mix, rem, k);
        more += 1;
    }
    assert_eq!(std::mem::size_of::<Action>(), 8);
    let mut p = Program::default();
    p.slots.push([0; 16]);
    p.widths.push(1);
    let mut marks = [Action::default(); MAX_MARKS];
    let mut n = 0;
    assert_eq!(page(&p, &[0], &mut [0; 16], 0, 0, &mut marks, &mut n), None);
    assert_eq!(
        page(&p, &[1, 0], &mut [0; 16], 0, 0, &mut marks, &mut n),
        None
    );
    assert_eq!(page(&p, &[0, 0], &mut [], 0, 0, &mut marks, &mut n), None);
    p.widths.clear();
    assert_eq!(
        page(&p, &[0, 0], &mut [0; 16], 0, 0, &mut marks, &mut n),
        None
    );
    assert!(!prepare(&mut p, k));
    println!(
        "exact boundaries {} assignments, capacities, canaries and refusals",
        values.len() * 2 + 128 + 9 + more
    );
}
