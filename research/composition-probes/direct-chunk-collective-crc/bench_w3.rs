#![forbid(unsafe_code)]

extern crate simd_crc;

use mibz2::{
    bits::Bits,
    block::{read_item, Item},
    crc, Kernels,
};
use simd_crc::{MatrixShifter, Span, WeightedAtom};
use std::time::Instant;

struct BlockW3 {
    crc: u32,
    stream_id: usize,
    raw_len: usize,
    expanded_len: usize,
    /// Whole contiguous expanded logical output (for A0 floor).
    whole: Vec<u8>,
    /// Expanded bytes in descending-root physical order (+16B red zone).
    exp_phys_buf: Vec<u8>,
    exp_spans: Vec<Span>,
    /// Raw bytes in descending-root physical order (+16B red zone).
    raw_phys_buf: Vec<u8>,
    /// Per-piece atoms in descending-root physical order (CSR via `piece_atom_starts`).
    phys_atoms: Vec<WeightedAtom>,
    piece_atom_starts: Vec<u32>,
    piece_exp_lens: Vec<u32>,
    /// Logical traversal order over descending-root physical pieces.
    order: Vec<u32>,
    /// Pre-materialized logical `WeightedAtom` sequence (for separating atom-build vs verify).
    logical_atoms: Vec<WeightedAtom>,
    /// Precomputed per-piece zero-initialised CRC (for MatrixShifter combine-only baseline).
    piece_crc0: Vec<u32>,
}

#[derive(Default)]
struct WeightedTotals {
    blocks: usize,
    n: usize,
    decoded: usize,
    lf_probes: usize,
    events: usize,
    arcs: usize,
    ignored: usize,
    accept: usize,
    known: usize,
    pieces: usize,
    max_pieces_in_blk: usize,
    edited: usize,
    resize: usize,
    zero: usize,
    one: usize,
    atfront: usize,
    localslack: usize,
    needs: usize,
    shipped_lookups: usize,
    whole_lookups: usize,
    total_atoms: usize,
}

fn build_w3_blocks(data: &[u8], k: Kernels) -> (Vec<BlockW3>, Vec<u32>, WeightedTotals) {
    let mut blocks = Vec::with_capacity(431);
    let mut stream_want_crcs = Vec::new();
    let mut totals = WeightedTotals::default();

    let mut pos = 0usize;
    let mut stream_id = 0usize;
    while pos < data.len() {
        assert_eq!(&data[pos..pos + 4], b"BZh9");
        let mut br = Bits::at(data, 8 * (pos as u64 + 4));
        let mut syms = Vec::new();
        loop {
            let base = br.bit_pos();
            match read_item(&mut br, 9, syms).unwrap() {
                Item::Block(b) => {
                    // 1. Parse Priority-N active selectors (exact same policy as priority.rs & weighted.cpp)
                    let active = parse_priority_n(Bits::at(data, base), &b);

                    // 2. Build L, F, counts, psi, LF
                    let mut l = Vec::new();
                    let mut counts = [0u32; 256];
                    mibz2::mtf::mtf(&b, &mut l, &mut counts, k).unwrap();
                    let n = l.len();
                    let orig_ptr = b.orig_ptr as usize;

                    let mut c_start = [0u32; 256];
                    let mut head = 0u32;
                    for a in 0..256 {
                        c_start[a] = head;
                        head += counts[a];
                    }
                    assert_eq!(head as usize, n);

                    let mut f_col = vec![0u8; n];
                    for a in 0..256 {
                        let st = c_start[a] as usize;
                        let len = counts[a] as usize;
                        f_col[st..st + len].fill(a as u8);
                    }

                    let mut psi = vec![0u32; n];
                    let mut lf = vec![0u32; n];
                    let mut cur_c = c_start;
                    for (i, &a) in l.iter().enumerate() {
                        let y = cur_c[a as usize] as usize;
                        psi[y] = i as u32;
                        lf[i] = y as u32;
                        cur_c[a as usize] += 1;
                    }

                    // 3. Persistent III Weigh::build — exact D = Psi^4(union I(aaaa))
                    // Row y is in D iff the 4 preceding cyclic bytes L[y], L[LF(y)], L[LF^2(y)], L[LF^3(y)]
                    // are all equal (equivalently F[x..x+3] == a when x = LF^4(y) -> y = Psi^4(x)).
                    struct WNode {
                        y: u32,
                        next: u32,
                        gap: u32,
                        label: u8,
                        count: u8,
                        root: bool,
                        accept: bool,
                        skip: bool,
                    }
                    const INF: u32 = u32::MAX;
                    let mut nodes: Vec<WNode> = Vec::new();
                    let mut alarm = INF;
                    for y in 0..n {
                        let a = l[y];
                        let y1 = lf[y] as usize;
                        if l[y1] != a {
                            continue;
                        }
                        let y2 = lf[y1] as usize;
                        if l[y2] != a {
                            continue;
                        }
                        let y3 = lf[y2] as usize;
                        if l[y3] != a {
                            continue;
                        }
                        let mut skip = n < 5;
                        let mut x = y;
                        for j in 0..4 {
                            if skip {
                                break;
                            }
                            if x == orig_ptr {
                                skip = true;
                            } else if j < 3 {
                                x = lf[x] as usize;
                                totals.lf_probes += 1;
                            }
                        }
                        if skip {
                            totals.ignored += 1;
                        }
                        if y == orig_ptr && n >= 4 {
                            alarm = nodes.len() as u32;
                        }
                        nodes.push(WNode {
                            y: y as u32,
                            next: INF,
                            gap: 0,
                            label: a,
                            count: f_col[y],
                            root: true,
                            accept: false,
                            skip,
                        });
                    }
                    // Link each candidate to nearest prior non-skipped candidate within 1..=4 LF steps
                    for i in 0..nodes.len() {
                        if nodes[i].skip && (i as u32) != alarm {
                            continue;
                        }
                        let mut y = nodes[i].y as usize;
                        for j in 1..=4u32 {
                            y = lf[y] as usize;
                            totals.lf_probes += 1;
                            if y == orig_ptr {
                                break;
                            }
                            if let Ok(k_idx) = nodes.binary_search_by_key(&(y as u32), |nd| nd.y) {
                                if !nodes[k_idx].skip {
                                    assert_eq!(nodes[k_idx].next, INF);
                                    nodes[k_idx].next = i as u32;
                                    nodes[i].gap = j;
                                    nodes[i].root = false;
                                    totals.arcs += 1;
                                    break;
                                }
                            }
                        }
                    }

                    // Accept along disjoint chains (dist >= 5)
                    for i in 0..nodes.len() {
                        if nodes[i].root && (!nodes[i].skip || (i as u32) == alarm) {
                            let mut dist = 5u32;
                            let mut cur = i as u32;
                            while cur != INF {
                                totals.events += 1;
                                dist += nodes[cur as usize].gap;
                                if dist >= 5 {
                                    assert_ne!(cur, alarm, "missing count alarm on valid wikidata");
                                    nodes[cur as usize].accept = true;
                                    totals.accept += 1;
                                    dist = 0;
                                }
                                cur = nodes[cur as usize].next;
                            }
                        }
                    }

                    // Dense map row -> accepted node index (exact weighted.cpp diagnostic structure)
                    let mut accept_at = vec![INF; n];
                    for (idx, nd) in nodes.iter().enumerate() {
                        if nd.accept {
                            accept_at[nd.y as usize] = idx as u32;
                        }
                    }

                    // 4. Priority-N non-primary selected links: next[y+k] = x+k, pred[x+k] = 1
                    let mut next = vec![INF; n];
                    let mut pred = vec![false; n];
                    let mut c_cur = c_start;
                    let mut x_row = 0usize;
                    let mut factor = 1usize;
                    let mut chosen = 0usize;
                    for (j, &s) in b.syms[..b.syms.len() - 1].iter().enumerate() {
                        let width = if s < 2 { (s as usize + 1) * factor } else { 1 };
                        factor = if s < 2 { factor * 2 } else { 1 };
                        let a = l[x_row];
                        let y = c_cur[a as usize] as usize;
                        c_cur[a as usize] += width as u32;
                        if active[j / 50] {
                            for kk in 0..width {
                                if x_row + kk != orig_ptr {
                                    assert_eq!(next[y + kk], INF);
                                    next[y + kk] = (x_row + kk) as u32;
                                    pred[x_row + kk] = true;
                                    chosen += 1;
                                }
                            }
                        }
                        x_row += width;
                    }
                    assert_eq!(x_row, n);
                    totals.known += chosen;

                    // 5. Emit all roots = n - chosen pieces in descending-root physical order
                    let roots = n - chosen;
                    totals.pieces += roots;
                    totals.max_pieces_in_blk = totals.max_pieces_in_blk.max(roots);

                    let mut root_to_pid = vec![INF; n];
                    let mut piece_last = Vec::with_capacity(roots);
                    let mut raw_phys_buf = Vec::with_capacity(n + 16);
                    let mut exp_phys_buf = Vec::with_capacity(n + 16);
                    let mut exp_spans = Vec::with_capacity(roots);
                    let mut phys_atoms = Vec::with_capacity(roots + 64);
                    let mut piece_atom_starts = Vec::with_capacity(roots + 1);
                    let mut piece_exp_lens = Vec::with_capacity(roots);
                    let mut piece_crc0 = Vec::with_capacity(roots);

                    piece_atom_starts.push(0);
                    let mut pid = 0u32;
                    for i in (0..n).rev() {
                        if pred[i] {
                            continue;
                        }
                        root_to_pid[i] = pid;
                        pid += 1;

                        let exp_start = exp_phys_buf.len() as u32;
                        let mut x = i;
                        let mut raw_cnt = 0usize;
                        let mut exp_cnt = 0usize;
                        let mut events_in_piece = 0usize;
                        let mut peak = 0i32;
                        let mut lit_start = raw_phys_buf.len() as u32;
                        let mut lit_len = 0u32;

                        loop {
                            let ak = accept_at[x];
                            if ak != INF {
                                let nd = &nodes[ak as usize];
                                assert_eq!(nd.count, f_col[x]);
                                if events_in_piece == 0 && raw_cnt == 0 {
                                    totals.atfront += 1;
                                }
                                if nd.count == 0 {
                                    totals.zero += 1;
                                } else if nd.count == 1 {
                                    totals.one += 1;
                                }
                                events_in_piece += 1;
                                // Flush pending raw literal span before run vertex
                                if lit_len > 0 {
                                    phys_atoms.push(WeightedAtom::raw(lit_start, lit_len));
                                    lit_len = 0;
                                }
                                phys_atoms.push(WeightedAtom::run(nd.label, nd.count));
                                // Store raw byte too (not referenced by run atom)
                                raw_phys_buf.push(f_col[x]);
                                lit_start = raw_phys_buf.len() as u32;

                                exp_phys_buf.resize(exp_phys_buf.len() + nd.count as usize, nd.label);
                                raw_cnt += 1;
                                exp_cnt += nd.count as usize;
                                peak = peak.max((exp_cnt as i32) - (raw_cnt as i32));
                            } else {
                                let byte = f_col[x];
                                raw_phys_buf.push(byte);
                                lit_len += 1;
                                exp_phys_buf.push(byte);
                                raw_cnt += 1;
                                exp_cnt += 1;
                                peak = peak.max((exp_cnt as i32) - (raw_cnt as i32));
                            }
                            if next[x] == INF {
                                break;
                            }
                            x = next[x] as usize;
                        }
                        if lit_len > 0 {
                            phys_atoms.push(WeightedAtom::raw(lit_start, lit_len));
                        }
                        if events_in_piece > 0 {
                            totals.edited += 1;
                            if exp_cnt != raw_cnt {
                                totals.resize += 1;
                            }
                        }
                        if peak > 0 {
                            totals.needs += 1;
                            totals.localslack += peak as usize;
                        }

                        piece_last.push(x as u32);
                        piece_atom_starts.push(phys_atoms.len() as u32);
                        piece_exp_lens.push(exp_cnt as u32);
                        exp_spans.push(Span {
                            start: exp_start,
                            len: exp_cnt as u32,
                        });
                        totals.shipped_lookups += simd_crc::shipped_table_lookups(exp_cnt);
                        let p_slice = &exp_phys_buf[exp_start as usize..exp_start as usize + exp_cnt];
                        piece_crc0.push(crc::update(0, p_slice));
                    }
                    assert_eq!(pid as usize, roots);
                    assert_eq!(raw_phys_buf.len(), n);
                    let expanded_len = exp_phys_buf.len();

                    // 6. Recover logical traversal order via psi(piece_last[pid]) from orig_ptr
                    let mut order = Vec::with_capacity(roots);
                    let mut whole = Vec::with_capacity(expanded_len);
                    let mut logical_atoms = Vec::with_capacity(phys_atoms.len());
                    let mut cur_x = orig_ptr;
                    for _ in 0..roots {
                        let p = root_to_pid[cur_x];
                        assert_ne!(p, INF);
                        root_to_pid[cur_x] = INF;
                        order.push(p);
                        let sp = exp_spans[p as usize];
                        whole.extend_from_slice(
                            &exp_phys_buf[sp.start as usize..(sp.start + sp.len) as usize],
                        );
                        let a0 = piece_atom_starts[p as usize] as usize;
                        let a1 = piece_atom_starts[p as usize + 1] as usize;
                        logical_atoms.extend_from_slice(&phys_atoms[a0..a1]);
                        cur_x = psi[piece_last[p as usize] as usize] as usize;
                    }
                    assert_eq!(cur_x, orig_ptr);
                    assert_eq!(whole.len(), expanded_len);
                    assert_eq!(crc::crc32(&whole, k), b.crc);

                    totals.blocks += 1;
                    totals.n += n;
                    totals.decoded += expanded_len;
                    totals.whole_lookups += simd_crc::shipped_table_lookups(expanded_len);
                    totals.total_atoms += logical_atoms.len();

                    raw_phys_buf.resize(n + 16, 0);
                    exp_phys_buf.resize(expanded_len + 16, 0);

                    blocks.push(BlockW3 {
                        crc: b.crc,
                        stream_id,
                        raw_len: n,
                        expanded_len,
                        whole,
                        exp_phys_buf,
                        exp_spans,
                        raw_phys_buf,
                        phys_atoms,
                        piece_atom_starts,
                        piece_exp_lens,
                        order,
                        logical_atoms,
                        piece_crc0,
                    });

                    syms = b.syms;
                    syms.clear();
                }
                Item::End(stream_crc) => {
                    stream_want_crcs.push(stream_crc);
                    break;
                }
            }
        }
        stream_id += 1;
        pos = br.bit_pos().div_ceil(8) as usize;
    }
    (blocks, stream_want_crcs, totals)
}

fn parse_priority_n(mut br: Bits, b: &mibz2::block::Symbols) -> Vec<bool> {
    assert_eq!(br.bits(24), 0x314159);
    assert_eq!(br.bits(24), 0x265359);
    assert_eq!(br.bits(32), b.crc);
    assert!(!br.bit());
    assert_eq!(br.bits(24), b.orig_ptr);
    let flags = br.bits(16);
    let mut alphabet = 0;
    for _ in 0..flags.count_ones() {
        alphabet += br.bits(16).count_ones();
    }
    assert_eq!(alphabet + 1, u32::from(b.eob));
    let tables = br.bits(3) as usize;
    let n = br.bits(15) as usize;
    let mut front: Vec<_> = (0..tables).collect();
    let mut which = Vec::with_capacity(n);
    for _ in 0..n {
        let mut i = 0;
        while br.bit() {
            i += 1;
            assert!(i < tables);
        }
        front[..=i].rotate_right(1);
        which.push(front[0]);
    }
    let mut h = vec![0u32; tables];
    for weight in &mut h {
        let mut len = br.bits(5);
        for j in 0..alphabet + 2 {
            while br.bit() {
                if br.bit() {
                    len -= 1;
                } else {
                    len += 1;
                }
                assert!((1..=20).contains(&len));
            }
            if j < 2 {
                *weight += 1u32 << (20 - len);
            }
        }
    }
    assert!(!br.overran() && n >= b.syms.len().div_ceil(50));
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|&i| {
        let score = 3 * h[which[i]]
            + h[which[i.saturating_sub(1)]]
            + h[which[(i + 1).min(n - 1)]];
        (std::cmp::Reverse(score), i)
    });
    let mut active = vec![false; n];
    for &i in &order[..n / 2] {
        active[i] = true;
    }
    active
}

fn median_iqr(mut v: Vec<f64>) -> (f64, f64, f64) {
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    (v[n / 2], v[(3 * n) / 4] - v[n / 4], v[0])
}

fn main() {
    let k = Kernels::detect();
    assert!(k.clmul(), "x86_64 PCLMULQDQ required");
    let data = std::fs::read("corpora/wikidata.bz2").expect("corpora/wikidata.bz2 missing");
    let (blocks, stream_want_crcs, tot) = build_w3_blocks(&data, k);

    // Exact match against Persistent III's weighted.txt (4adb502cb6d6cc07d4b7cf35431b9bbb1fb19459)
    assert_eq!(tot.blocks, 431);
    assert_eq!(tot.n, 209_706_557);
    assert_eq!(tot.decoded, 209_700_196);
    assert_eq!(tot.lf_probes, 84_203);
    assert_eq!(tot.events, 12_029);
    assert_eq!(tot.arcs, 0);
    assert_eq!(tot.ignored, 1);
    assert_eq!(tot.accept, 12_029);
    assert_eq!(tot.known, 185_062_748);
    assert_eq!(tot.pieces, 24_643_809);
    assert_eq!(tot.max_pieces_in_blk, 186_672);
    assert_eq!(tot.edited, 11_985);
    assert_eq!(tot.resize, 11_522);
    assert_eq!(tot.zero, 10_752);
    assert_eq!(tot.one, 463);
    assert_eq!(tot.atfront, 344);
    assert_eq!(tot.localslack, 4_391);
    assert_eq!(tot.needs, 813);
    assert_eq!(stream_want_crcs.len(), 12);

    println!(
        "W3_WEIGHTED_CENSUS\tblocks={}\tn={}\tdecoded={}\tpieces={}\tmean_B={:.2}\tmax_blk_pcs={}\taccept={}\tedited={}\tatfront={}\tone={}\tzero={}\tlf_probes={}\tslack={}\tneeds={}\tshipped_lookups={}\twhole_lookups={}\ttotal_atoms={}",
        tot.blocks,
        tot.n,
        tot.decoded,
        tot.pieces,
        (tot.decoded as f64) / (tot.pieces as f64),
        tot.max_pieces_in_blk,
        tot.accept,
        tot.edited,
        tot.atfront,
        tot.one,
        tot.zero,
        tot.lf_probes,
        tot.localslack,
        tot.needs,
        tot.shipped_lookups,
        tot.whole_lookups,
        tot.total_atoms
    );

    // 1. Exact verification across ALL 431 blocks + ALL 12 combined stream CRCs on every arm
    let shifter = MatrixShifter::new();
    let mut scratch = Vec::new();
    let mut atom_scratch = Vec::new();
    let mut gather_buf = Vec::with_capacity(1 << 20);
    let mut stream_acc = vec![0u32; stream_want_crcs.len()];

    for b in &blocks {
        stream_acc[b.stream_id] = stream_acc[b.stream_id].rotate_left(1) ^ b.crc;

        // A0 whole
        assert_eq!(crc::crc32(&b.whole, k), b.crc);

        // A1 shipped expanded
        let mut st = !0u32;
        for &pid in &b.order {
            let sp = b.exp_spans[pid as usize];
            st = crc::update_with(st, &b.exp_phys_buf[sp.start as usize..(sp.start + sp.len) as usize], k);
        }
        assert_eq!(!st, b.crc);

        // A2 short16+Barrett expanded
        assert_eq!(
            simd_crc::verify_short16_barrett_u32(
                &b.exp_phys_buf,
                b.expanded_len,
                &b.exp_spans,
                &b.order,
                k
            ),
            b.crc
        );

        // A3 gather + whole
        gather_buf.clear();
        for &pid in &b.order {
            let sp = b.exp_spans[pid as usize];
            gather_buf.extend_from_slice(&b.exp_phys_buf[sp.start as usize..(sp.start + sp.len) as usize]);
        }
        assert_eq!(crc::crc32(&gather_buf, k), b.crc);

        // C MatrixShifter (Persistent III weighted.hpp)
        let mut s_acc = 0u32;
        for &pid in &b.order {
            let len = b.exp_spans[pid as usize].len;
            s_acc = shifter.shift(s_acc, len) ^ b.piece_crc0[pid as usize];
        }
        let s_final = !(s_acc ^ shifter.shift(!0u32, b.expanded_len as u32));
        assert_eq!(s_final, b.crc);

        // M1a expanded logical
        assert_eq!(
            simd_crc::verify_m1a_logical_u32(
                &b.exp_phys_buf,
                b.expanded_len,
                &b.exp_spans,
                &b.order,
                k
            ),
            b.crc
        );

        // M1b expanded physical
        assert_eq!(
            simd_crc::verify_m1b_physical_u32(
                &b.exp_phys_buf,
                b.expanded_len,
                &b.exp_spans,
                &b.order,
                &mut scratch,
                k
            ),
            b.crc
        );

        // M3b raw weighted atoms logical (ZERO RLE1 expansion!)
        assert_eq!(
            simd_crc::verify_m3b_weighted_atoms(
                &b.raw_phys_buf,
                b.raw_len,
                &b.logical_atoms,
                b.expanded_len,
                k
            ),
            b.crc
        );

        // M3b raw weighted pieces physical (ZERO RLE1 expansion, ZERO payload scatter!)
        assert_eq!(
            simd_crc::verify_m3b_weighted_pieces_phys(
                &b.raw_phys_buf,
                b.raw_len,
                &b.phys_atoms,
                &b.piece_atom_starts,
                &b.piece_exp_lens,
                &b.order,
                b.expanded_len,
                &mut scratch,
                k
            ),
            b.crc
        );
    }
    assert_eq!(stream_acc, stream_want_crcs, "12/12 stream combined CRCs");
    println!("W3_EXACT\t431/431_blocks\t12/12_streams\t9/9_arms_exact");

    // 2. Interleaved timed rounds (1 warmup + 7 timed) across all 431 blocks (24,643,809 pieces)
    let rounds = 7usize;
    let arm_names = [
        "A0_whole_crc",
        "A1_shipped_expanded_log",
        "A2_short16_barrett_expanded_log",
        "A3_gather_clmul_expanded",
        "C_shifter_combine_only",
        "C_shifter_full_crc_plus_combine",
        "M1a_direct_chunk_expanded_log",
        "M1b_direct_chunk_expanded_phys",
        "M3b_raw_weighted_atoms_log",
        "M3b_raw_weighted_charged_build_log",
        "M3b_raw_weighted_phys",
    ];
    let n_arms = arm_names.len();
    let mut times = vec![Vec::with_capacity(rounds); n_arms];
    let mut black_box = 0u64;

    for r in 0..=rounds {
        for arm in 0..n_arms {
            let t0 = Instant::now();
            let mut acc = 0u64;
            match arm {
                0 => {
                    for b in &blocks {
                        acc ^= crc::crc32(&b.whole, k) as u64;
                    }
                }
                1 => {
                    for b in &blocks {
                        let mut st = !0u32;
                        for &pid in &b.order {
                            let sp = b.exp_spans[pid as usize];
                            st = crc::update_with(
                                st,
                                &b.exp_phys_buf[sp.start as usize..(sp.start + sp.len) as usize],
                                k,
                            );
                        }
                        acc ^= (!st) as u64;
                    }
                }
                2 => {
                    for b in &blocks {
                        acc ^= simd_crc::verify_short16_barrett_u32(
                            &b.exp_phys_buf,
                            b.expanded_len,
                            &b.exp_spans,
                            &b.order,
                            k,
                        ) as u64;
                    }
                }
                3 => {
                    for b in &blocks {
                        gather_buf.clear();
                        for &pid in &b.order {
                            let sp = b.exp_spans[pid as usize];
                            gather_buf.extend_from_slice(
                                &b.exp_phys_buf[sp.start as usize..(sp.start + sp.len) as usize],
                            );
                        }
                        acc ^= crc::crc32(&gather_buf, k) as u64;
                    }
                }
                4 => {
                    for b in &blocks {
                        let mut s_acc = 0u32;
                        for &pid in &b.order {
                            let len = b.exp_spans[pid as usize].len;
                            s_acc = shifter.shift(s_acc, len) ^ b.piece_crc0[pid as usize];
                        }
                        acc ^= (!(s_acc ^ shifter.shift(!0u32, b.expanded_len as u32))) as u64;
                    }
                }
                5 => {
                    for b in &blocks {
                        let mut s_acc = 0u32;
                        for &pid in &b.order {
                            let sp = b.exp_spans[pid as usize];
                            let pc = crc::update(
                                0,
                                &b.exp_phys_buf[sp.start as usize..(sp.start + sp.len) as usize],
                            );
                            s_acc = shifter.shift(s_acc, sp.len) ^ pc;
                        }
                        acc ^= (!(s_acc ^ shifter.shift(!0u32, b.expanded_len as u32))) as u64;
                    }
                }
                6 => {
                    for b in &blocks {
                        acc ^= simd_crc::verify_m1a_logical_u32(
                            &b.exp_phys_buf,
                            b.expanded_len,
                            &b.exp_spans,
                            &b.order,
                            k,
                        ) as u64;
                    }
                }
                7 => {
                    for b in &blocks {
                        acc ^= simd_crc::verify_m1b_physical_u32(
                            &b.exp_phys_buf,
                            b.expanded_len,
                            &b.exp_spans,
                            &b.order,
                            &mut scratch,
                            k,
                        ) as u64;
                    }
                }
                8 => {
                    for b in &blocks {
                        acc ^= simd_crc::verify_m3b_weighted_atoms(
                            &b.raw_phys_buf,
                            b.raw_len,
                            &b.logical_atoms,
                            b.expanded_len,
                            k,
                        ) as u64;
                    }
                }
                9 => {
                    for b in &blocks {
                        atom_scratch.clear();
                        for &pid in &b.order {
                            let a0 = b.piece_atom_starts[pid as usize] as usize;
                            let a1 = b.piece_atom_starts[pid as usize + 1] as usize;
                            atom_scratch.extend_from_slice(&b.phys_atoms[a0..a1]);
                        }
                        acc ^= simd_crc::verify_m3b_weighted_atoms(
                            &b.raw_phys_buf,
                            b.raw_len,
                            &atom_scratch,
                            b.expanded_len,
                            k,
                        ) as u64;
                    }
                }
                10 => {
                    for b in &blocks {
                        acc ^= simd_crc::verify_m3b_weighted_pieces_phys(
                            &b.raw_phys_buf,
                            b.raw_len,
                            &b.phys_atoms,
                            &b.piece_atom_starts,
                            &b.piece_exp_lens,
                            &b.order,
                            b.expanded_len,
                            &mut scratch,
                            k,
                        ) as u64;
                    }
                }
                _ => unreachable!(),
            }
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            black_box ^= acc;
            if r > 0 {
                times[arm].push(ms);
            }
        }
    }

    let total_bytes = tot.decoded as f64;
    let (a0, _, _) = median_iqr(times[0].clone());
    let (a1, _, _) = median_iqr(times[1].clone());
    let (a2, _, _) = median_iqr(times[2].clone());
    let (c_full, _, _) = median_iqr(times[5].clone());

    println!("\n=== W3 PERSISTENT III WEIGHTED RELOCATION (209.70 MB, 431 blocks, 24,643,809 pieces, mean 8.51 B, N={rounds}) ===");
    println!("arm\tmedian_ms\tiqr_ms\tmin_ms\teff_GBs\tratio_vs_A0\tspeedup_vs_A1\tspeedup_vs_A2\tspeedup_vs_Shifter");
    for arm in 0..n_arms {
        let (med, iqr, min) = median_iqr(times[arm].clone());
        let gbs = (total_bytes / 1e9) / (med / 1000.0);
        println!(
            "{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}x\t{:.3}x\t{:.3}x\t{:.3}x",
            arm_names[arm],
            med,
            iqr,
            min,
            gbs,
            med / a0,
            a1 / med,
            a2 / med,
            c_full / med
        );
    }
    eprintln!("black_box_w3={black_box}");
}
