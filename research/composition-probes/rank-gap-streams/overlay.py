"""Joint worker overlay. No installed decoder files are modified."""

from stage import cut, once, read


def combined(front, arena, op, api):
    front = once(front, 'pub(crate) struct SplitRuns {',
                 'pub(crate) struct SplitRuns {\n    pub(crate) use_rank: bool,')
    front = once(front, '            thin_runs: Vec::new(),',
                 '            use_rank: false,\n            thin_runs: Vec::new(),')
    marker = '    // ---- Post-loop O(strips)'
    front = once(front, marker, '''
    sr.use_rank = crate::rank_test::rank_enabled();
    if sr.use_rank {
        return finish_rank(sr, thin_cnt, n, b.orig_ptr);
    }
''' + marker)
    # Classic record fallback only needs positions and widths. Reconstitute
    # the sparse count here, once, if the worker actually asks for it.
    tally = cut(front, '        for ((dst, &thin), &thick)', '        // Merge')
    front = once(front, tally, '''
        if self.use_rank {
            *counts = self.thin_cnt;
            for r in &self.raw_strips {
                counts[(r.wb & 255) as usize] += r.wb >> 8;
            }
        } else {
''' + tally + '        }\n')
    front = once(front, 'si < self.ns && pos == self.strips[3 * si]',
                 '''si < self.ns && pos == (if self.use_rank {
                    self.raw_strips[si].from
                } else { self.strips[3 * si] })''')
    front = once(front, 'let wb = self.strips[3 * si + 2];',
                 '''let wb = if self.use_rank { self.raw_strips[si].wb }
                          else { self.strips[3 * si + 2] };''')
    # Both hands share the downstream loop and the same code addresses.
    arena = arena.replace('(ns, n, thin, stats, most, scratch_out)',
                          '(ns, n, thin, stats, most, scratch_out, None)')
    old = cut(arena, '    fn induced_out_scratch_flat_with<L: Links>(', '        let tape =')
    signature = once(old, '        scratch_out: &mut [u8],',
                     '''        scratch_out: &mut [u8],
        rank: Option<&crate::runs::split16::SplitRuns>,''')
    arena = once(arena, old, '''
    pub(in crate::open) fn induced_rank(
        &mut self, sr: &crate::runs::split16::SplitRuns, stats: &mut Counts, tail: &mut [u8]
    ) -> Option<[usize; 256]> {
        if self.wide(sr.ns) || self.rle_meta.enabled { return None; }
        self.induced_out_scratch_flat_with::<Narrow>(
            sr.ns, sr.n as u32, &sr.thin_cnt, stats, Self::nodes_most(sr.ns), tail, Some(sr))
    }

''' + signature)
    s = arena[arena.index(signature):]
    builder = cut(s, '        e.node(0, 0);', '        let (mut remaining')
    arena = once(arena, builder, '''
        let widest = if let Some(sr) = rank {
            assert_eq!(L::STRIDE, 4);
            let (nodes, w) = rank_nodes(sr, hdr, e.a, e.tape.limit);
            e.nodes = nodes;
            stats.open_nodes = nodes as usize - 1;
            w
        } else {
            let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
''' + builder + '''            widest
        };
''')
    s = arena[arena.index(signature):]
    s = s.replace('        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);\n', '', 1)
    arena = arena[:arena.index(signature)] + s
    marker = '            // SAFETY: invariant I holds.'
    arena = once(arena, marker, '''            // For the rank branch, rank_nodes establishes I directly.
            // Every interval has endpoints in [0,nodes), both range boundaries
            // are explicitly closed, each loaded ID is checked in range,
            // and all words have offsets <= 255 <= tape.limit.
''' + marker)
    s = op[op.index('    pub(crate) fn try_run_split_with_settle('):]
    s = once(s, '|| sr.strips.len() < 3 * sr.ns',
             '|| (!sr.use_rank && sr.strips.len() < 3 * sr.ns)')
    setup = cut(s, '            let all = ', '            self.bands.clear();')
    first = cut(setup, '            let all = ', '            let need = ')
    size = cut(setup, '            let need = ', '            {\n                let (strips_raw')
    copy = setup[len(first)+len(size):]
    assert first + size + copy == setup
    s = once(s, setup, size + '''
            self.rle_meta.reset();
            if !sr.use_rank {
''' + first + copy + '''
                if self.rle_meta.enabled { self.rle_meta.first = first; }
            }
''')
    calls = cut(s, '            self.offsets.clear();', '            let bits = ')
    s = once(s, calls, '''
            self.offsets.clear();
            let cursors = if sr.use_rank {
                self.induced_rank(sr, &mut stats, &mut out[self.flatq.used_bytes..])?
            } else {
                self.induced_out_scratch_flat(ns, n as u32, &sr.thin_cnt,
                    &mut stats, &mut out[self.flatq.used_bytes..])
            };
            crate::rank_test::constructed();
''')
    op = op[:op.index('    pub(crate) fn try_run_split_with_settle(')] + s
    api = once(api, '                    s.runs.materialize_split_to_cap127();',
               '''                    crate::rank_test::retried();
                    s.runs.materialize_split_to_cap127();''')
    api += '\npub mod rank_test {\n' + read('worker.rs') + '\n}\n'
    return front, arena, op, api
