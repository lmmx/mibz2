"""Apply inside a disposable archive of e5275876."""
from pathlib import Path

source = Path('src/open.rs')
s = source.read_text()
def sub(a, b):
    global s
    assert s.count(a) == 1, (a, s.count(a))
    s = s.replace(a,b)
sub('pub struct Kernel {', '''pub struct Kernel {
    rungs: levels::Machine,''')
sub('        let first = starts(all);\n        let mut write = starts(thick);', '''        let first = starts(all);
        let alt = if INDUCE && QUEUE {
            self.rungs.make(&self.edges[..3*ns], &all, &thin, n, &mut self.bands,
                &mut self.inline16, &mut self.lens, &mut self.spelling, &mut stats)
        } else { None };
        let mut cursors = if let Some(c) = alt {
            #[cfg(audit)]
            eprintln!("admit {n}");
            c
        } else {
        let mut write = starts(thick);''')
sub('        let mut cursors = if INDUCE {','        let cursors = if INDUCE {')
sub('        stats.bands = self.bands.len();','''        cursors
        };
        stats.bands = self.bands.len();''')
source.write_text(s+'\nmod levels;\n')
(source.with_suffix('')/'levels.rs').write_bytes(Path(__file__).with_name('levels.rs').read_bytes())
