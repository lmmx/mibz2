// F23. Only the part between the initial page checks and the exact
// suffix differs from the Offset control. The short group is identical.
    const MODE: u8 = SQ_MODE;
    const LOCAL: bool = MODE != 0;
    const SPAN: bool = MODE == 2;
    const CAPACITY: usize = if SPAN { 256 } else { MAX_MARKS };

    let origin = if SPAN { *used } else { 0 };
    let mut next = if SPAN { 0 } else { *used };
    // A tile before a page is shorter than 32 KiB. At most 254 earlier
    // marks have committed at least 129 bytes each. One page can add
    // at most 256 marks. Exact suffixes still receive the global cursor.
    let records = marks.get_mut(origin..)?.first_chunk_mut::<CAPACITY>()?;
    let size = dst.len();
    let guard = 4096 + p.sq_high;
    let limit = VIEW.checked_sub(guard)?;
    let last = size.saturating_sub(VIEW);
    while raw.len() >= 16 && size >= VIEW && size - d >= guard {
        let base = d.min(last);
        let view: &mut [u8; VIEW] = dst.get_mut(base..base + VIEW)?.try_into().ok()?;
        let mut off = d - base;
        let bias = (base as u32).wrapping_sub(tile_start as u32);
        count("window_open", 1);
        if off != 0 {
            count("window_clamp", 1);
        }
        loop {
            // A borrowed window may precede the current tile. Keep
            // starts in u16, full ends in usize. Before every run
            // at least 4096 + H bytes are still in the same window.
            debug_assert!(off <= limit && limit <= 61_440);
            count("views", 1);
            if base + off > last {
                count("clamp", 1);
            }
            if base < tile_start {
                count("window_negative", 1);
            }
            // SQ_GROUP_RUN
            let Some(code) = ex else {
                break;
            };
            debug_assert!(off < 65536);
            let pos = usize::from(off as u16);
            let (at, n) = first(p, code as usize, &mut view[pos..pos + HEAD])?;
            debug_assert!(n > INLINE && n <= p.sq_high);
            count("stores_long", HEAD);
            count("long_visits", 1);
            if n > HEAD {
                extend(p, code as usize, at, n, &mut view[pos..])?;
                if base < tile_start {
                    count("window_negative_mark", 1);
                }
                let relative = if LOCAL {
                    // The true result is in 0..(32768 + 256 * 16384).
                    // The low word is exact even if base < tile_start.
                    bias.wrapping_add(pos as u32)
                } else {
                    (base + pos - tile_start) as u32
                };
                debug_assert_eq!(relative as usize, base + off - tile_start);
                let mark = Action {
                    start: relative,
                    code,
                    len: n as u16,
                };
                if SPAN {
                    debug_assert!(next < 256);
                    records[usize::from(next as u8)] = mark;
                    next += 1;
                } else if LOCAL {
                    *records.get_mut(next)? = mark;
                    next += 1;
                } else {
                    *records.get_mut(*used)? = mark;
                    *used += 1;
                }
                count("actions", 1);
                count("group_actions", 1);
                count("omitted", n);
            }
            off += n;
            if raw.len() < 16 || off > limit {
                break;
            }
            count("window_reuse", 1);
        }
        d = base + off;
    }
    if LOCAL {
        *used = origin + next;
    }
