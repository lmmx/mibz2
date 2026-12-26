                if ORDERED {
                    // In byte a, the bands take successive slices of one
                    // increasing queue. Only the locations of those slices
                    // in edges are permuted. J3 lies in J2, itself in J1.
                    // Thus every y hit here passed both old AA filters.
                    let bands = &o.bands;
                    let slice = |j: usize| {
                        let b = bands[j];
                        let before = if j == 0 { 0 } else { bands[j - 1].end() };
                        (b.dst(), b.end() - before)
                    };
                    let (mut l, mut h) = (s0, s1);
                    while l < h {
                        let mid = (l + h) >> 1;
                        let (dst, span) = slice(mid);
                        if edges[(dst + span - 1) as usize] & mask < lo3 {
                            l = mid + 1;
                        } else {
                            h = mid;
                        }
                    }
                    while l < s1 {
                        let (dst, span) = slice(l);
                        if edges[dst as usize] & mask >= hi3 {
                            break;
                        }
                        emit_band_range_hits(
                            dst, span, lo3, hi3, 3, ab, edges, bits, mask, lens, inline16, spelling,
                            hits,
                        );
                        l += 1;
                    }
                    continue;
                }
