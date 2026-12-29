"""Exploratory mechanisms. Measurements never select an arm inside the decoder."""
def apply(arm,edit,C,B):
    if arm in ('park','park64','both'):
        threshold=65536 if arm=='park64' else 4096
        edit(C,'    pre: Vec<u8>,', '''    pre: Vec<u8>,
    spare: Vec<u8>,''')
        edit(C,'impl Buffer {',f'''impl Buffer {{
    fn protect(&mut self, n: usize) {{
        if n <= {threshold} && self.pre.len() > 65536 && self.spare.len() <= 65536 {{
            mem::swap(&mut self.pre, &mut self.spare);
        }}
    }}

    fn restore(&mut self) {{
        if self.spare.len() > self.pre.len() {{
            mem::swap(&mut self.pre, &mut self.spare);
        }}
    }}
''')
        edit(C,'            buf.pre.reserve(n.saturating_sub(buf.pre.len()));','''            buf.protect(n);
            buf.pre.reserve(n.saturating_sub(buf.pre.len()));''')
        edit(C,'            if s.inverse.invert_in_place(&mut s.ll, &s.counts, ptr) {','''            buf.protect(n);
            if s.inverse.invert_in_place(&mut s.ll, &s.counts, ptr) {''')
        edit(C,'Work::Finish(buf, dst, stored) => {','Work::Finish(mut buf, dst, stored) => {')
        edit(C,'self.state.lock().unwrap().free.push(buf);','''buf.restore();
                    self.state.lock().unwrap().free.push(buf);''')
    if arm in ('hint','hint2'):
        edit(C,"fn take(&self) -> Option<Work<'a>>","fn take(&self, bits: &[u64], bytes: usize) -> Option<Work<'a>>")
        edit(C,'while let Some(job) = self.take()','while let Some(job) = self.take(bits, data.len())')
        edit(C,'return Some(Work::Plan(n, st.free.pop().unwrap_or_default()));','''let end = bits.get(n + 1).copied().unwrap_or((bytes as u64).saturating_mul(8));
                let short = end.saturating_sub(bits[n]) <= 4096 * 8;
                // A wrong hint changes only which already free allocation is used.
                let index = st.free.iter().rposition(|b| (b.pre.len() <= 65536) == short);
                let buf = match index {
                    Some(i) => st.free.swap_remove(i),
                    None => '''+('st.free.pop().unwrap_or_default()' if arm=='hint' else 'Buffer::default()')+''',
                };
                return Some(Work::Plan(n, buf));''')
    if arm in ('slack','both'):
        # Change only production's reservation closure, leave attempt_within & limit probes exact.
        edit(B,'crate::demand_zero::try_zeroed(capacity).or_else(|| {','''let guess = capacity.saturating_add((capacity / 8).min(64 << 20));
            let expanded = (capacity >= 8 << 20 && guess <= reserve)
                .then(|| crate::demand_zero::try_zeroed(guess)).flatten();
            expanded.or_else(|| crate::demand_zero::try_zeroed(capacity)).or_else(|| {''')
