"""Build the certificate over an archived kernel. Use the same CRC hook and lane guard as lift."""
import sys
from shared import Path, d, replace
p=Path('src/open.rs')
s0=p.read_text()
s0=replace(s0,'pub struct Kernel {','pub struct Kernel {\n    boundaries:Vec<usize>,')
s0=replace(s0,'        stats.bands = self.bands.len();','''        self.boundaries.clear();
        self.boundaries.extend_from_slice(&cursors);
        stats.bands = self.bands.len();''')
p.write_text(s0+'\n'+(d/('closed.rs' if 'closed' in sys.argv else 'grammar.rs')).read_text()+(d/'guard.rs').read_text())
