// Additional functions appended inside the census module by the staging script.
pub(crate) fn additions(sr: &crate::runs::split16::SplitRuns, singletons: &[usize]) {
    STATE.with_borrow_mut(|t| {
        let inserted = usize::from(t.inserted);
        let mut v = vec![inserted, sr.runs + inserted - sr.thin_runs.len()];
        let mut pos = 0;
        let mut thin = sr.thin_runs.iter();
        let mut nrecords = [0usize; 256];
        for s in sr.strips.chunks_exact(3) {
            while pos < s[0] as usize {
                let &r = thin.next().unwrap();
                nrecords[(r >> 8) as usize] += 1;
                v.push((r & 255) as usize);
                pos += (r & 255) as usize;
            }
            assert_eq!(pos, s[0] as usize);
            if v.len() > 2 {
                *v.last_mut().unwrap() |= 32;
            }
            pos += (s[2] >> 8) as usize;
        }
        for &r in thin {
            nrecords[(r >> 8) as usize] += 1;
            v.push((r & 255) as usize);
            pos += (r & 255) as usize;
        }
        assert_eq!(pos, sr.n);
        assert_eq!(v.len(), sr.thin_runs.len() + 2);
        if !t.inserted {
            assert_eq!(v[1], sr.ns)
        }
        record(t, 14, &v);
        let mut win = vec![sr.m as usize, sr.mark as usize];
        win.extend_from_slice(singletons);
        record(t, 17, &win);
        t.records = nrecords.to_vec();
    });
}

pub(crate) fn ramp(a: usize, q: &[usize]) {
    STATE.with_borrow_mut(|t| {
        let mut v = vec![usize::from(t.inserted), t.records[a]];
        v.extend_from_slice(q);
        record(t, 16, &v);
    })
}
