        let Some((code, hint)) = ex else { break };
        let front = p.sq_heads.get(code as usize - SLOTS)?;
        let pos = (off as u16) as usize;
        view[pos..pos + HEAD].copy_from_slice(&front.bytes);
        count("head_read", 1);
        count("stores_long", HEAD);
        count("long_visits", 1);
        if front.key == u16::MAX {
            let n = u16::from_le_bytes(front.sizes) as usize;
            debug_assert!(n > HEAD);
            extend(p, code as usize, 0, n, dst.get_mut(d..)?)?;
            *marks.get_mut(*used)? = Action {
                start: (d - tile_start) as u32,
                code,
                len: n as u16,
            };
            *used += 1;
            count("actions", 1);
            count("group_actions", 1);
            count("omitted", n);
            d += n;
        } else {
            let next = if LOOK { hint } else { peek(raw) };
            let take = usize::from(front.key == next);
            count("probes", 1);
            count("provisions", usize::from(front.key != 0));
            count("boundary", usize::from(raw.is_empty()));
            count("fused", take);
            count("fused_long", take * usize::from((next as usize) >= SLOTS));
            count("fused_short", take * usize::from((next as usize) < SLOTS));
            count("fused_bytes", take * (front.sizes[1] - front.sizes[0]) as usize);
            raw = raw.get(2 * take..)?;
            d += usize::from(front.sizes[take]);
        }
