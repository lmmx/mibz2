# Reuse the existing, safe byte-view operation. Only visibility changes.
change(src/'open/out_tail_tour.rs','fn edges_as_bytes_mut(edges:', 'pub(super) fn edges_as_bytes_mut(edges:')
flat.write_text(flat.read_text().replace("let tape = FlatSlice::create(scratch_out)?;", "", 1))
before(flat,'assert!(edges.len() >= hdr_words + nodes_words);','''
        let size = hdr_words + nodes_words;
        let positioned = matches!(rank,Some((_,_,Some(_))));
        let (edges, bytes) = if positioned {
            let (table, rest) = edges.split_at_mut(size);
            let words = super::super::out_tail_tour::edges_as_bytes_mut(rest);
            (table, &mut words[..scratch_out.len().min(FLAT_SPACE + 32)])
        } else {
            (edges.as_mut_slice(),scratch_out)
        };
        let tape = FlatSlice::create(bytes)?;
''')
change(op,'''let need = (5 * ns + 4 * Self::nodes_most(ns)).max(m as usize);
        if self.edges.len() < need {
            self.edges.resize(need, 0);
        }''','''let nodes = 5 * ns + 4 * Self::nodes_most(ns);
        let need = (nodes + if self.rle_meta.enabled { (1 << 17) + 8 } else {0}).max(m as usize);
        if self.edges.len() < need {
            if self.rle_meta.enabled {
                // No prior values survive on the positioned path. Leave unwritten pages cold.
                self.edges = vec![0; need.max(1<<18)];
            } else {
                self.edges.resize(need, 0);
            }
        }''')
