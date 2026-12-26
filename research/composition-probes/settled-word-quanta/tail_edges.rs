// Verify metadata, padding and failure at every supported LONG width
// without assuming that a real bzip2 file exercises all of them.
pub(super) fn tail_edges() {
    let k = crate::Kernels::detect();
    let mut p = Program::default();
    let mut layout = crate::open::sq_layout::Layout::default();
    assert!(layout.begin(1, &mut p.slots, &mut p.widths));
    p.sq_packed = layout.packed;
    p.sq_first = SLOTS;
    p.sq_raw_end = SLOTS;

    // Ensure that genuinely used starts occur on both sides of
    // u16::MAX and 2^18. The dictionary contains both raw LONGs
    // and unused short ordinals followed by additional LONGs.
    let mut next = 0x37_01_44_06u32;
    let mut specifications = Vec::new();
    let mut holes = Vec::new();
    let mut source_residues = [false; 64];
    for n in (17..=16_384).chain([129, 16384, 17]) {
        if n % 127 == 0 {
            holes.push(p.slots.len() - SLOTS);
            p.slots.push([0x24; INLINE]);
            p.widths.push(3);
        }
        let id = u16::try_from(p.slots.len()).unwrap();
        let a = p.long.len();
        source_residues[a % 64] = true;
        for _ in 0..n {
            next = next.wrapping_mul(1664525).wrapping_add(1013904223);
            p.long.push((next >> 24) as u8);
        }
        p.slots
            .push(crate::open::long_slot(a as u32, p.long.len() as u32));
        p.widths.push(crate::open::LONG);
        specifications.push((id, a, n));
    }
    assert!(source_residues.iter().all(|&v| v));
    assert!(super::prepare(&mut p, k));
    assert_eq!(p.sq_high, 16384);
    assert_eq!(p.sq_heads.len(), specifications.len() + holes.len());
    // SQ_FIELDS
    for index in holes {
        assert_eq!(p.sq_heads[index].n, 0);
    }

    let mut good = 0;
    let mut refused = 0;
    let mut seen = [false; 255];
    let mut buf = [0x93; 16_384 + 128];
    for (id, a, n) in specifications {
        let code = usize::from(id);
        let offset = 1 + (n * 29 % 64);
        let stop = HEAD.max((n + 63) & !63);
        let total = offset + stop;
        buf[..total + 32].fill(0x93);
        let head = read_head(&p, code, &mut buf[offset..offset + HEAD]).unwrap();
        assert_eq!(usize::from(head.n), n);
        assert_eq!(head.bytes, p.long[a..a + HEAD]);
        if n > HEAD {
            let tail = &mut buf[offset..total - 1];
            assert_eq!(continue_word(&p, code, head, tail), None);
            assert!(tail[HEAD..].iter().all(|&x| x == 0x93));
            refused += 1;
            continue_word(&p, code, head, &mut buf[offset..total]).unwrap();
        }
        seen[(stop - HEAD) / 64] = true;
        assert_eq!(buf[offset..total], p.long[a..a + stop]);
        assert!(buf[..offset].iter().all(|&x| x == 0x93));
        assert!(buf[total..total + 32].iter().all(|&x| x == 0x93));
        good += 1;
    }
    assert!(seen.iter().all(|&b| b));
    assert!(read_head(&p, p.slots.len(), &mut buf[..HEAD]).is_none());
    assert_eq!(good, 16_371);
    assert_eq!(refused, 16_258);
    println!(
        "tail {good} head and span checks, {refused} clipped refusals, all residues and all 255 line counts"
    );
    tail_page_edges();
}
