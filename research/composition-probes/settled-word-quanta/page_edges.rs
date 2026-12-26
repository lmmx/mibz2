// Verification only. Put prior marks in the current tile, borrow an
// offset view, and independently check each inserted action and the CRC.
pub(super) fn page_edges() {
    let k = crate::Kernels::detect();
    let mut cases = 0;
    let mut multiple = 0;
    let mut negative = 0;
    let mut boundary = 0;
    let mut capacity = 0;
    let mut exact = 0;
    for longest in [128, 129, 193, 257, 512, 16_384] {
        let mut p = Program::default();
        let mut layout = crate::open::sq_layout::Layout::default();
        assert!(layout.begin(1, &mut p.slots, &mut p.widths));
        let mut add = |byte, width| {
            let id = layout.insert([byte; 16], width, &mut p.slots, &mut p.widths);
            u16::try_from(id).unwrap()
        };
        let zero = add(0xde, 0);
        let single = add(0xea, 1);
        let wide = add(0x5a, 16);
        p.sq_packed = layout.packed;
        p.sq_first = SLOTS;
        p.sq_raw_end = SLOTS;
        let mut ids = Vec::new();
        for n in [
            17, 63, 64, 121, 127, 128, 129, 191, 192, 193, 255, 256, 257, 512, 16_384,
        ] {
            if n > longest {
                break;
            }
            let id = p.slots.len() as u16;
            let start = p.long.len();
            p.long.extend((0..n).map(|j| (n * 3 + 17 * j) as u8));
            p.slots
                .push(crate::open::long_slot(start as u32, p.long.len() as u32));
            p.widths.push(crate::open::LONG);
            ids.push(id);
        }
        assert!(super::prepare(&mut p, k));
        let mut check = |codes: &[u16],
                         prior: usize,
                         before: usize,
                         slack: usize,
                         alignment: usize| {
            assert!(prior <= 254 && codes.len() <= 256);
            let mut marks = [Action::default(); MAX_MARKS];
            let mut expected = Vec::new();
            let mut plan = Vec::new();
            let mut append = |code: u16| {
                let slot = &p.slots[code as usize];
                let width = p.widths[code as usize];
                if width == crate::open::LONG {
                    let (start, end) = extent(slot);
                    let n = end - start;
                    if n > HEAD {
                        plan.push((expected.len() as u32, code, n as u16));
                    }
                    expected.extend_from_slice(&p.long[start..end]);
                } else {
                    expected.extend_from_slice(&slot[..width as usize]);
                }
            };
            for _ in 0..prior {
                append(ids[6]);
            }
            for &word in codes {
                append(word);
            }
            for (m, &(start, code, len)) in marks.iter_mut().zip(&plan).take(prior) {
                *m = Action { start, code, len };
            }
            let mut used = prior;
            let pos = 129 * prior;
            let start = before + pos;
            let end = before + expected.len();
            let len = end + slack;
            let raw: Vec<u8> = codes.iter().flat_map(|c| c.to_le_bytes()).collect();
            let mut buf = vec![0xcd; alignment + len + 129];
            let dst = &mut buf[alignment..alignment + len];
            dst[before..start].copy_from_slice(&expected[..pos]);
            crate::sq::begin();
            let result = page(&p, &raw, dst, start, before, &mut marks, &mut used);
            let row = crate::sq::end();
            assert_eq!(
                result,
                Some(end),
                "n={longest}, before={before}, slack={slack}"
            );
            assert_eq!(used, plan.len());
            assert!(dst[before..end] == expected);
            assert!(dst[..before].iter().all(|&x| x == 0xcd));
            for (m, &item) in marks.iter().zip(&plan) {
                assert_eq!((m.start, m.code, m.len), item);
            }
            assert!(marks[used..]
                .iter()
                .all(|m| (m.start, m.code, m.len) == (0, 0, 0)));
            let incoming = (end as u32).wrapping_mul(0xad7b6195);
            let got =
                super::fold::tile::<HEAD>(incoming, &dst[before..end], &marks[..used], &p.slots, k);
            assert_eq!(got, crate::crc::update_bytewise(incoming, &expected));
            assert!(buf[..alignment].iter().all(|&b| b == 0xcd));
            assert!(buf[alignment + len..].iter().all(|&b| b == 0xcd));
            let get = |key| row.get(key).copied().unwrap_or(0);
            assert_eq!(get("window_open") + get("window_reuse"), get("views"));
            assert_eq!(get("actions"), used - prior);
            multiple += usize::from(get("window_open") >= 3);
            negative += get("window_negative_mark");
            capacity += usize::from(used == 510);
            if longest == 128 && start == 61_440 && len == VIEW && codes.len() == 256 {
                assert_eq!(get("window_open"), 1);
                assert_eq!(get("exact_calls"), 0);
                assert!(end >= 65_536);
                boundary += 1;
            }
            exact += usize::from(get("exact_calls") > 0 && slack == 0);
            cases += 1;
        };
        let top = *ids.last().unwrap();
        let prior = if longest >= 129 { 254 } else { 0 };
        for a in 0..64 {
            let mut mixed = Vec::with_capacity(256);
            for i in 0..256 {
                mixed.push(match (a + i) % 7 {
                    0 => zero,
                    1 => single,
                    2 => wide,
                    3 => 512 + i as u16,
                    4 => ids[(a + i) % ids.len()],
                    5 => ids[0],
                    _ => {
                        if longest < 129 {
                            top
                        } else {
                            ids[6]
                        }
                    }
                });
            }
            let n = [1, 7, 8, 9, 15, 16, 17, 249, 255, 256][a % 10];
            check(&mixed[..n], prior, 70000, 0, a);
            check(&mixed, 0, 70000, 4096 + p.sq_high, a);
            check(&mixed, prior, 17, VIEW, a);
            if longest == 128 {
                let mut all = [wide; 256];
                check(&all, 0, 61_440, 128, a);
                let index = a % ids.len();
                let (x, y) = extent(&p.slots[ids[index] as usize]);
                all[255] = ids[index];
                check(&all, 0, 61_440, 144 - (y - x), a);
            }
        }
        for pad in [0, 1, 63, 64, 4095, 4096, VIEW] {
            check(&[top; 256], prior, 70000, pad, pad % 64);
            if longest >= 129 {
                check(&[ids[6]; 256], prior, 70000, pad, pad % 64);
            }
        }
    }
    assert!(multiple > 0 && negative > 0 && boundary == 128 && capacity > 0 && exact > 0);
    println!("pages {cases} assignments, {multiple} repeated rebases, {negative} negative-bias marks, {boundary} high offsets, {capacity} full actions, {exact} exact endings");
}
