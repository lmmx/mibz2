// Verification build only. A crafted sample controls preparation.
// The actual next post-edit code controls how many bytes may commit.
pub(super) fn follow_edges() {
    use crate::open::{LONG, long_slot, sq_layout::Layout, sq_moment::at_seal};
    let k = crate::Kernels::detect();
    let mut seen = 0;
    let mut hits = 0;
    let mut ends = 0;
    let mut full = 0;
    let mut buf = vec![0xa9; VIEW + 128];
    let cut: u32 = SQ_CUT;
    for n in 17..=HEAD {
        let mut p = Program::default();
        let mut layout = Layout::default();
        assert!(layout.begin(1, &mut p.slots, &mut p.widths));
        let mut pool = vec![];
        for len in 0..=16 {
            pool.push(layout.insert([128 + len; INLINE], len, &mut p.slots, &mut p.widths) as u16);
        }
        assert_eq!(pool[0], 256);
        p.sq_first = SLOTS;
        p.sq_raw_end = SLOTS + 1;
        p.sq_packed = layout.packed;
        let mut add = |len: usize| {
            let id = p.slots.len() as u16;
            let offset = p.long.len();
            p.long
                .extend((0..len).map(|i| (i * 71 + len * 3 + id as usize) as u8));
            p.slots.push(long_slot(offset as u32, p.long.len() as u32));
            p.widths.push(LONG);
            id
        };
        let main = add(n);
        let extra = add(17);
        let wide = add(129);
        let mut sized = |len| if len <= INLINE { pool[len] } else { add(len) };
        let fit = sized(128 - n);
        let over = sized(129 - n);
        let tape = p.long.len();
        let mut targets = vec![
            512, pool[0], pool[1], pool[16], main, extra, wide, fit, over,
        ];
        targets.sort_unstable();
        targets.dedup();
        let src = p.long[..n].to_vec();
        for span in [cut - 1, cut] {
            let slot = &mut p.slots[main as usize];
            let flags = at_seal(true, &src, slot, 1, span);
            assert_eq!(flags, crate::open::interval_rle::scan_long_word_flags(&src));
            let mid = (1 + span / 2) as usize;
            let saved = u32::from_le_bytes(slot[8..12].try_into().unwrap()) as usize;
            assert_eq!(saved, if span >= cut { mid + 1 } else { 0 });
            for &other in &targets {
                let mut links = vec![0u32; 64];
                links[mid] = ((main as u32) << 6) | 63;
                links[63] = (other as u32) << 6;
                p.long.truncate(tape);
                assert!(super::prepare(&mut p, k, &links, 6));
                let word = |id: u16| {
                    let slot = &p.slots[id as usize];
                    match p.widths[id as usize] {
                        LONG => {
                            let (at, end) = extent(slot);
                            &p.long[at..end]
                        }
                        w => &slot[..w as usize],
                    }
                };
                let m = word(other).len();
                let usable = span >= cut && m > 0 && n + m <= HEAD;
                let head = &p.sq_heads[0];
                assert_eq!(head.key, if usable { other } else { 0 });
                assert_eq!(head.sizes, [n as u8, (n + usize::from(usable) * m) as u8]);
                assert_eq!(&head.bytes[..n], &src);
                if usable {
                    assert_eq!(&head.bytes[n..n + m], word(other));
                }
                for lane in 0..8 {
                    for (len, correct) in
                        [(8, true), (9, true), (16, false), (17, true), (256, true)]
                    {
                        let mut ids = vec![514; len];
                        ids[lane] = main;
                        if lane + 1 < len {
                            ids[lane + 1] = if correct { other } else { 513 };
                        }
                        if len > 9 {
                            ids[lane + 2] = wide;
                        }
                        let raw: Vec<_> = ids.iter().flat_map(|x| x.to_le_bytes()).collect();
                        let mut expected = Vec::new();
                        let mut actions = vec![];
                        for &id in &ids {
                            let bytes = word(id);
                            if bytes.len() > HEAD {
                                actions.push((expected.len() as u32, id, bytes.len() as u16));
                            }
                            expected.extend_from_slice(bytes);
                        }
                        let mut marks = [Action::default(); MAX_MARKS];
                        let mut used = 0usize;
                        let align = 1 + seen % 64;
                        let at = 61_440 - 64;
                        let end = at + expected.len();
                        let incoming = 0x6735ef91;
                        buf[align + at - 1..=align + VIEW].fill(0xa9);
                        crate::sq::begin();
                        let got = page(
                            &p,
                            &raw,
                            &mut buf[align..align + VIEW],
                            at,
                            at,
                            &mut marks,
                            &mut used,
                        );
                        let r = crate::sq::end();
                        let take = usable && correct && lane + 1 < len;
                        assert_eq!(r.get("fused").copied().unwrap_or(0), usize::from(take));
                        assert_eq!(got, Some(end));
                        assert_eq!(used, actions.len());
                        for (a, want) in marks[..used].iter().zip(actions) {
                            assert_eq!((a.start, a.code, a.len), want);
                        }
                        let actual = &buf[align + at..align + end];
                        assert_eq!(actual, &expected);
                        assert_eq!(
                            super::fold::tile::<HEAD>(
                                incoming,
                                actual,
                                &marks[..used],
                                &p.slots,
                                k
                            ),
                            crate::crc::update_bytewise(incoming, &expected)
                        );
                        assert_eq!(buf[align + at - 1], 0xa9);
                        assert_eq!(buf[align + VIEW], 0xa9);
                        seen += 1;
                        hits += usize::from(take);
                        ends += usize::from(lane + 1 == len);
                        full += usize::from(take && n + m == HEAD);
                    }
                }
            }
        }
    }
    assert!(hits > 0 && ends > 0 && full > 0);
    println!("followers {seen} placements, {hits} matches, {ends} terminal and {full} full joins");
}
