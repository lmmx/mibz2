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
    if arm in ('exchange','prefix'):
        edit(C,'struct Decoder {','''struct Decoder {
    idle: Vec<u8>,''')
        if arm=='exchange':
            edit(C,'        let s = &mut self.scratch;', '''        if self.idle.len() > buf.pre.len() {
            mem::swap(&mut self.idle, &mut buf.pre);
        }
        let s = &mut self.scratch;''')
            pre='''if n <= 4096 && buf.pre.len() > 65536 && self.idle.len() <= 65536 {
                mem::swap(&mut self.idle, &mut buf.pre);
            }'''
        else:
            edit(C,'struct Buffer {','''struct Buffer {
    used: Option<usize>,''')
            edit(C,'        let s = &mut self.scratch;', '''        buf.used = None;
        let mut preserve = false;
        let s = &mut self.scratch;''')
            pre='''preserve = n <= 4096 && buf.pre.len() > 65536;
            if preserve {
                mem::swap(&mut self.idle, &mut buf.pre);
            }'''
            edit(C,'        self.syms = b.syms;\n        Some(Plan {','''        if preserve && buf.pre.len() <= 4096 {
            let count = buf.pre.len();
            self.idle.get_mut(..count)?.copy_from_slice(&buf.pre);
            mem::swap(&mut self.idle, &mut buf.pre);
            buf.used = Some(count);
        }
        self.syms = b.syms;
        Some(Plan {''')
            # Present a bounded logical view to every finish path.
            edit(C,'        if let Some(sum) = self.settled_crc {','''        let pre = self.pre.get(..self.used.unwrap_or(self.pre.len()))?;
        if let Some(sum) = self.settled_crc {''')
            for old,new in [('if self.pre.len() != dst.len()', 'if pre.len() != dst.len()'),
                            ('dst.copy_from_slice(&self.pre);','dst.copy_from_slice(pre);')]:
                # Both settled and literal paths have this line.
                for context in ([('self.settled_crc {','return None;'),('self.runs.is_empty() {','return None;')] if old.startswith('if') else []):
                    part=context[0]+'\n            '+old
                    edit(C,part,part.replace(old,new))
            for next_line in ['return Some(sum);','return Some(sum);']:
                pass
            edit(C,'dst.copy_from_slice(&self.pre);\n            return Some(sum);\n        }\n        #[cfg', 'dst.copy_from_slice(pre);\n            return Some(sum);\n        }\n        #[cfg')
            edit(C,'dst.copy_from_slice(&self.pre);','dst.copy_from_slice(pre);')
            edit(C,'!crc::update_with(!0, &self.pre, k)','!crc::update_with(!0, pre, k)')
            for expr in ['src..from','src..src + SHORT','src..']:
                edit(C,'self.pre.get('+expr+')','pre.get('+expr+')')
        for line in ['buf.pre.reserve(n.saturating_sub(buf.pre.len()));',
                     'if s.inverse.invert_in_place(&mut s.ll, &s.counts, ptr) {']:
            edit(C,line,pre+'\n            '+line)
    if arm=='envelope':
        edit(B,'struct Budget {','''struct Budget {
    nominal: usize,''')
        edit(B,'let mut weight = 0usize;','''let mut weight = 0usize;
    let mut nominal = 0usize;''')
        edit(B,'let estimate = if first && next', '''if !first || !next {
            nominal = nominal.saturating_add(level as usize * 100_000);
        }
        let estimate = if first && next''')
        edit(B,'Some(Budget { capacity, workers })','Some(Budget { nominal, capacity, workers })')
        edit(B,'first: impl FnOnce(usize) -> Option<Vec<u8>>','first: impl FnOnce(usize, usize) -> Option<Vec<u8>>')
        edit(B,'first(shape.capacity.min(limit))?', 'first(shape.capacity.min(limit), shape.nominal)?')
        edit(B,'|capacity| {','''|capacity, nominal| {
            let guess = nominal.saturating_add(nominal / 128);
            if capacity >= 8 << 20 && capacity < nominal
                && guess <= reserve && guess - capacity <= (capacity / 4).min(64 << 20)
            {
                if let Some(dst) = crate::demand_zero::try_zeroed(guess) {
                    return Some(dst);
                }
            }''')
        for size in ['capacity.min(reserve)','capacity.min(reserve).min(limit)']:
            line='|capacity| crate::demand_zero::try_zeroed('+size+')'
            edit(B,line,line.replace('|capacity|','|capacity, _|'))
    if arm in ('inline64','inline192'):
        size=arm[6:]
        edit(C,'struct Decoder {','''struct Decoder {
    idle: Vec<u8>,''')
        for line in ['buf.pre.reserve(n.saturating_sub(buf.pre.len()));',
                     'if s.inverse.invert_in_place(&mut s.ll, &s.counts, ptr) {']:
            edit(C,line,'''if n <= SHORT_JOB && buf.pre.len() > SHORT_JOB {
                mem::swap(&mut self.idle, &mut buf.pre);
            }
            '''+line)
        edit(C,"enum Work<'a> {",'''const SHORT_JOB: usize = '''+size+''';

enum Packet {
    Ready([u8; SHORT_JOB]),
    Full(Buffer),
}

enum Work<'a> {''')
        edit(C,'Finish(Buffer,','Finish(Packet,')
        edit(C,'pending: Vec<Option<Buffer>>,','pending: Vec<Option<Packet>>,')
        edit(C,'                    st.pending[i] = Some(buf);','''                    #[cfg(feature = "out-scratch-flat")]
                    let program = buf.program.as_ref().is_some_and(|p| p.len > 0);
                    #[cfg(not(feature = "out-scratch-flat"))]
                    let program = false;
                    st.pending[i] = Some(if !program && buf.runs.is_empty()
                        && buf.pre.len() == plan.len && plan.len <= SHORT_JOB {
                        let mut bytes = [0; SHORT_JOB];
                        bytes[..plan.len].copy_from_slice(&buf.pre);
                        if decoder.idle.len() > buf.pre.len() {
                            mem::swap(&mut decoder.idle, &mut buf.pre);
                        }
                        st.free.push(buf);
                        Packet::Ready(bytes)
                    } else {
                        Packet::Full(buf)
                    });''')
        edit(C,'Work::Finish(buf, dst, stored) => {','''Work::Finish(Packet::Ready(bytes), dst, stored) => {
                    let src = bytes.get(..dst.len())?;
                    if !crc::update_with(!0, src, k) != stored {
                        return None;
                    }
                    dst.copy_from_slice(src);
                }
                Work::Finish(Packet::Full(buf), dst, stored) => {''')
