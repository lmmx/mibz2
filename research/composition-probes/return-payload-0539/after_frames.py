"""F1. Keep the lifetime of loaned frames exactly as in the external control."""
assert arm in ('fz','f1')
overlay = arm!='fz'
change(op,'''let need = (5 * ns + 4 * Self::nodes_most(ns)).max(r.m as usize);
        if self.edges.len() < need {
            self.edges.resize(need, 0);
        }''','''let prefix = 5 * ns + 4 * Self::nodes_most(ns);
        let split = self.rle_meta.enabled && 5 * ns >= 1024;
        let need = (prefix + if split {PHRASE_WORDS} else {0}).max(r.m as usize);
        if self.edges.len() < need {
            if split {
                // No links or copies of strips are read before replacement here.
                self.edges = vec![0; need.max(1 << 18)];
            } else {
                self.edges.resize(need, 0);
            }
        }'''.replace('PHRASE_WORDS','(1 << 17) + 8' if overlay else '0'))
if overlay:
    change(op,'shelf.spell(&mut lent.words);','''if 5 * (ranks.strips.len() / 3) < 1024 {
            shelf.spell(&mut lent.words);
        }''')
    change(src/'open/out_tail_tour.rs','fn edges_as_bytes_mut(edges:', 'pub(super) fn edges_as_bytes_mut(edges:')
    flat.write_text(flat.read_text().replace('let tape = FlatSlice::create(scratch_out)?;', '', 1))
    before(flat,'assert!(edges.len() >= hdr_words + nodes_words);','''
        #[cfg(feature = "retained-ranks")]
        let split = hdr_words >= 1024 && matches!(rank, Some((_, _, Some(_))));
        #[cfg(not(feature = "retained-ranks"))]
        let split = false;
        // Reuse the suffix only when the separate long table fits in the dead header.
        let (edges, bytes) = if split {
            let (table, rest) = edges.split_at_mut(hdr_words + nodes_words);
            let words = super::super::out_tail_tour::edges_as_bytes_mut(rest);
            (table, &mut words[..FLAT_SPACE + 32])
        } else {
            (edges.as_mut_slice(),scratch_out)
        };
        let tape = FlatSlice::create(bytes)?;
        ''')
