"""Build the isolated screen from the patched tag and stock Cargo features."""
import json
import pathlib
import subprocess
import sys
import tempfile
import shutil
here = pathlib.Path(__file__).resolve().parent
src, fingerprint, out = map(pathlib.Path, sys.argv[1:])
features = json.loads(json.loads(fingerprint.read_text())['features'])
flags = [arg for f in features for arg in ['--cfg', f'feature="{f}"']]
with tempfile.TemporaryDirectory() as tmp:
    root = pathlib.Path(tmp)/'src'
    shutil.copytree(src, root)
    p = root/'stream.rs'
    text = p.read_text().replace('    next_probe: u64,','    next_probe: u64,\n    pub(crate) accepted: usize, pub(crate) transferred: usize,')
    text = text.replace('return Some((b, used));','self.accepted += 1; self.transferred += b.syms.bytes.len(); return Some((b, used));')
    assert text.count('self.accepted += 1;') == 1
    p.write_text(text)
    lib = root/'lib.rs'
    lib.write_text(lib.read_text()+'\n'+(here/'scan.rs').read_text())
    subprocess.run(['rustc', '--edition=2021','-O','-C','codegen-units=1',
                    '--crate-name','paired_scan',*flags,lib,'-o',out],check=True)
