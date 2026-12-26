// Verification only. Use the polynomial bit recurrence directly.
fn oracle(mut s: u32, bytes: &[u8]) -> u32 {
    for &b in bytes {
        s ^= u32::from(b) << 24;
        for _ in 0..8 {
            s = if s >> 31 == 0 {
                s << 1
            } else {
                (s << 1) ^ 0x04c11db7
            };
        }
    }
    s
}

fn check_lanes(v: [u128; 4]) {
    let mut bytes = [0; 64];
    for (part, x) in bytes.chunks_exact_mut(16).zip(v) {
        part.copy_from_slice(&x.to_be_bytes());
    }
    let s = oracle(0, &bytes);
    let lanes = v.map(V::from);
    assert_eq!(close(lanes), s);
    assert_eq!(compact(lanes), s);
}

fn feed(
    state: &mut State,
    dst: &[u8],
    start: usize,
    len: usize,
    positions: &[(usize, usize)],
    high: bool,
    sum: &mut u32,
) {
    let end = start + len;
    let mut after = 0;
    let mut marks = [Action::default(); 511];
    let used = positions.len();
    let space = if high { 65536 } else { used };
    let mut slots = vec![[0u8; 16]; space];
    for (j, &(at, n)) in positions.iter().enumerate() {
        assert!(at >= after && at + n <= len && used <= 510);
        let code = space - j - 1;
        let (seed, _) = crate::open::sq_moment::compute::<false>(&dst[start + at..start + at + n]);
        slots[code][8..].copy_from_slice(&seed.to_le_bytes());
        marks[j] = Action {
            start: at as u32,
            code: code as u16,
            len: n as u16,
        };
        after = at + n;
    }
    let k = Kernels::detect();
    let mut denied = State::new(*sum);
    assert_eq!(
        denied.tile(dst, start, end, &mut marks[..used], used, &slots, k),
        None
    );
    assert_eq!(denied.current(), *sum);
    crate::sq::begin();
    assert_eq!(
        state.tile(dst, start, end, &mut marks, used, &slots, k),
        Some(())
    );
    let row = crate::sq::end();
    let active = len > 0 && len <= 65535 && dst.len() >= WINDOW && (CARRY || used != 0);
    for (key, count) in [
        ("tile_calls", 1),
        ("empty_tiles", usize::from(used == 0)),
        ("frame_tiles", usize::from(active)),
        ("frame_compact", usize::from(active && POLICY == 1)),
        ("frame_marks", if active { used } else { 0 }),
        ("frame_fallback_marks", if active { 0 } else { used }),
        ("jump64", used),
    ] {
        assert_eq!(
            row.get(key).copied().unwrap_or(0),
            count,
            "key={key} len={len}, start={start}"
        );
    }
    if active {
        assert_eq!(marks[used].start as usize, len);
        assert_eq!(marks[used].len, 0);
    }
    *sum = oracle(*sum, &dst[start..end]);
    assert_eq!(
        state.current(),
        *sum,
        "len={len} start={start} marks={used}"
    );
}

pub(in crate::open) fn check() {
    for bit in 0..512 {
        let mut v = [0; 4];
        v[bit / 128] = 1u128 << (bit % 128);
        check_lanes(v);
    }
    check_lanes([u128::MAX; 4]);
    let mut seed = 0x8f44_7e01_b229_dd35u64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for _ in 0..1024 {
        check_lanes(std::array::from_fn(|_| {
            u128::from(next()) << 64 | u128::from(next())
        }));
    }
    let dst: Vec<u8> = (0..400000).map(|_| next() as u8).collect();
    let mut calls = 0;
    for rem in 0..64 {
        for groups in [0, 1, 2, 4, 17] {
            let n = if rem % 2 == 0 { 129 } else { 16384 };
            let prefix = (rem * 13 + groups) % 192;
            let gap = groups * 64 + rem;
            let last = prefix + n + gap;
            let len = last + 16384 + gap;
            let mut sum = next() as u32 | 1;
            let mut state = State::new(sum);
            assert_eq!(state.current(), sum);
            // origin+len == WINDOW. For groups==0 the actual
            // final seam begins at the largest u16 start.
            feed(
                &mut state,
                &dst[..WINDOW],
                WINDOW - len,
                len,
                &[(prefix, n), (last, 16384)],
                rem == 63,
                &mut sum,
            );
            calls += 1;
        }
    }
    for len in [65534, 65535, 65536, 65537] {
        for supplied in [WINDOW - 1, WINDOW, WINDOW + 1, WINDOW * 2] {
            let mut sum = next() as u32;
            let mut state = State::new(sum);
            feed(
                &mut state,
                &dst[..supplied],
                supplied - len,
                len,
                &[(0, 129), (len - 16384, 16384)],
                false,
                &mut sum,
            );
            calls += 1;
        }
    }
    // The real maximum is 254+256. 508 fits the u16 view.
    // The larger inputs exercise the unchanged, exact fallback.
    for count in [508, 509, 510] {
        let positions: Vec<_> = (0..count).map(|i| (129 * i, 129)).collect();
        let mut sum = next() as u32;
        let mut state = State::new(sum);
        feed(
            &mut state,
            &dst,
            17,
            129 * count,
            &positions,
            false,
            &mut sum,
        );
        calls += 1;
    }
    // Preserve arbitrary incoming states across ordinary pages, overflow,
    // zero-length calls, a change of view, and a final partial interval.
    for _ in 0..24 {
        let mut sum = next() as u32;
        let mut state = State::new(sum);
        let mut start = 0;
        for (len, marks) in [
            (37891, &[(1, 130), (1901, 364), (15117, 16384)][..]),
            (0, &[]),
            (173, &[]),
            (33111, &[]),
            (66001, &[(89, 143), (53000, 131)]),
            (32769, &[(0, 16384), (16384, 16384)]),
            (65535, &[(0, 129), (32769, 201), (65406, 129)]),
            (24138, &[(227, 772), (12751, 262)]),
            (8192, &[]),
            (0, &[]),
        ] {
            feed(&mut state, &dst, start, len, marks, false, &mut sum);
            start += len;
            calls += 1;
        }
    }
    let mut state = State::new(!0);
    let mut marks = [Action::default(); 2];
    let k = Kernels::detect();
    assert_eq!(state.tile(&dst, 20, 19, &mut marks, 0, &[], k), None);
    assert_eq!(
        state.tile(&dst, 3, dst.len() + 1, &mut marks, 0, &[], k),
        None
    );
    assert_eq!(state.tile(&dst, 0, 0, &mut marks, 1, &[], k), None);
    println!("frame 1537 lane states and {calls} tile calls, exact CRC and refusal");
}
