"""Copy exact baseline sources to an ignored build directory and add observation only."""
import argparse
import difflib
import shutil
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PIN = 'cae52bc5cc3cff0d8d35d90b2b90c19ef5249499'


def main():
    p = argparse.ArgumentParser()
    p.add_argument('destination', type=Path)
    args = p.parse_args()
    dest = args.destination.resolve()
    dest.mkdir(parents=True, exist_ok=True)
    files = subprocess.check_output(['git', 'ls-tree', '-r', '--name-only', PIN, 'src', 'examples', 'tests', 'benches', 'Cargo.toml', 'Cargo.lock'], cwd=ROOT, text=True).splitlines()
    for name in files:
        target = dest / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(subprocess.check_output(['git', 'show', f'{PIN}:{name}'], cwd=ROOT))
    endpoint = dest / 'src/open/endpoint.rs'
    full = endpoint.read_text()
    start = full.index('    fn eliminate<const SPIRALS: bool>')
    end = full.index('    /// An excursion followed', start)
    code = full[start:end]
    def replace(old, new):
        nonlocal code
        assert code.count(old) == 1, old
        code = code.replace(old, new)
    replace('        let room = if SPIRALS { SPIRAL_RULES * RULE } else { RULE };', '        let mut suffix_trace = SuffixTrace::new(L::STRIDE);\n        let room = if SPIRALS { SPIRAL_RULES * RULE } else { RULE };')
    replace('            if left == 0 {\n                break true;', '            if left == 0 {\n                suffix_trace.finish(self.a, "remaining");\n                break true;')
    replace('            if self.top + room > self.a.len() {\n                break false;', '            if self.top + room > self.a.len() {\n                suffix_trace.finish(self.a, "arena");\n                break false;')
    for expr in ['let q = (aw - 1) / bw;', 'let q = (bw - 1) / aw;']:
        replace('                    '+expr, '                    suffix_trace.spiral(self.a);\n                    '+expr)
    replace('            let w = aw.min(bw);', '            suffix_trace.step(self.a, x, y, aw, bw);\n            let w = aw.min(bw);')
    replace('                self.set_width(x, aw - w);\n            }\n        };', '                self.set_width(x, aw - w);\n            }\n            suffix_trace.after(self.a);\n        };\n        suffix_trace.emit(done);')
    code = full[:start] + code + full[end:] + '\n' + (HERE / 'trace.rs').read_text()
    endpoint.write_text(code)
    (dest / 'examples').mkdir(exist_ok=True)
    shutil.copyfile(HERE / 'driver.rs', dest / 'examples/suffix_trace.rs')
    patch = difflib.unified_diff(full.splitlines(keepends=True), code.splitlines(keepends=True), fromfile='a/src/open/endpoint.rs', tofile='b/src/open/endpoint.rs')
    (HERE / 'results/instrumentation.patch').write_text(''.join(patch))


if __name__ == '__main__':
    main()
