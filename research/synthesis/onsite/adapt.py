"""Apply in a fresh archive only. See build.sh."""
from pathlib import Path
d=Path(__file__).resolve().parent
def change(s,a,b):
    assert s.count(a)==1,(a,s.count(a))
    return s.replace(a,b)
def between(s,a,b,c):
    i=s.index(a)
    return s[:i]+c+s[s.index(b,i):]
p=Path('src/open/endpoint.rs')
s=p.read_text()
s=change(s,'const RULE: usize = 4;', 'const RULE: usize = 1;')
s=change(s,'(1 << ID_BITS) | (u32::from(byte) + 1)','u32::from(byte) + 1')
s=between(s,'        let (left_len, right_len)', '    /// `word` repeated', '''        // Products that do not fit are discarded before evaluation.
        // No part of induction reads this declaration, only its id.
        self.a[self.top] = left | (right << 16);
        self.top += 1;
        id
    }

''')
s=change(s,'            endpoint,\n            bands,','            endpoint,\n            pending,\n            bands,')
s=between(s,'        // After elimination the strip/order prefix','        let mut cursors = [0; 256];','''        pending.receive(&e.a[e.base..e.top], inline16, lens);
''')
s=between(s,'                if node_word != 0 {','                bands.push(Band::new', '''                let code = pending.request(node_word, a as u8, inline16, lens);
''')
p.write_text(s)
p=Path('src/open.rs')
s=p.read_text()
s=change(s,'pub struct Kernel {','''pub struct Kernel {
    pending: onsite::Book,''')
s=change(s,'''        if INDUCE && n >= 65_536 {
            self.spelling.reserve_exact(48 * 1024);
        }
''','')
s=change(s,'''        self.walk(n, stats.retained, mark, bits, out);
        Some(stats)''','''        if !INDUCE || !QUEUE || !self.pending.render(
            &mut self.edges[..stats.retained], mark, bits, n,
            self.predecessor.is_some() || !self.extra.is_empty(),
            &mut self.inline16, &mut self.lens, out,
        ) {
            out.clear();
            return None;
        }
        Some(stats)''')
s=change(s,'let xor = !lanes::fits(wide, self.lens.len(), m, bits);','let xor = false;')
p.write_text(s+'\nmod onsite;\n')
o=Path('research/inverse-floor/order.rs').read_text()
o=o[o.index('const A:'):o.index('    pub fn direct(')]+'}\n'
o=between(o,'    pub fn build(', '        let mask = (1 << bits) - 1;', '''    fn build(&mut self, links: &mut [u32], bits:u32, mark:u32, codes:usize) -> bool {
        self.count = 0;
        self.advances = 0;
        let m = links.len();
        let sentinel = (u32::MAX >> bits).min(65535);
        if codes > sentinel as usize || m < A {
            return false;
        }
''')
o=change(o,'t.mark as usize;', 'mark as usize;')
o=change(o,'        let links = s.links();\n','')
Path('src/open/onsite.rs').write_text((d/'book.rs').read_text()+o)
