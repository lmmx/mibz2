"""Create disposable Rust overlays from the frozen master pin. All timed code is local."""
import argparse
import hashlib
import importlib.util
import pathlib
import shutil
import subprocess

P = pathlib.Path(__file__).resolve().parent
ROOT = P.parents[3]
OUT = ROOT / "target/nibbles"
BASE = "36f630fede3cc69cb7c5995becd1f69a59a372b8"
V4_SHA256 = "dc5e2a29031e67f3785badebf45984849d5e5cb17615678e602ab724287325dd"


def replace(text, old, new):
    if text.count(old) != 1:
        raise ValueError(f"expected one occurrence of {old!r}")
    return text.replace(old, new)


def extract(pin, dest, *files):
    dest.mkdir(parents=True, exist_ok=True)
    archive = subprocess.check_output(["git", "archive", pin, *files], cwd=ROOT)
    subprocess.run(["tar", "-xf", "-"], cwd=dest, check=True, input=archive)


def module(path):
    spec = importlib.util.spec_from_file_location(path.stem, path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def nibbles(src, arm):
    page = src / "open/out_tail_tour.rs"
    t = page.read_text()
    t = '#![forbid(unsafe_code)]\n' + t[t.index('use super::{long_word, INLINE, LONG};'):]
    t = t[:t.index('#[inline(always)]\nfn write_u16_slice_le')] + t[t.index('impl Arena {'):]
    a = t.index('    #[cold]\n    #[inline(never)]\n    #[allow(clippy::too_many_arguments)]\n    fn evacuate_to_edges(')
    t = t[:a] + '}\n' + t[t.index('/// The end of phase 2'):]
    t = replace(t, 'const U16_PAGE_BYTES: usize = PAGE_CODES * 2;',
                'const U16_PAGE_BYTES: usize = PAGE_CODES / 2 * 3;')
    t = replace(t, 'if widths.len() > stop as usize || m > (1usize << bits) {',
                'if widths.len() > 4096 || widths.len() > stop as usize || m > (1usize << bits) {')
    t = replace(t, 'if max_pages >= usize::from(NONE_PAGE) || max_pages * U16_PAGE_BYTES > n {',
                'if max_pages >= usize::from(NONE_PAGE) || max_pages * WORDS > m || max_pages * U16_PAGE_BYTES > n {')
    t = replace(t, 'self.spell_out_u16_v2::<FLAT_LONG>(', 'self.spell_nibbles(')
    i = t.index('                let base = page_start(n, tpage, U16_PAGE_BYTES) + tlen * 2;')
    j = t.index('                seg_tail_len[part] = (tlen + len) as u16;', i)
    t = t[:i] + '''                let base = page_start(n, tpage, U16_PAGE_BYTES) + tlen / QUANTUM * Q_BYTES;
                if len != QUANTUM { batch[lane][len..].fill(0); }
                store(&batch[lane], (&mut out[base..base + Q_BYTES]).try_into().unwrap());
''' + t[j:]
    t += '\n' + (P / 'nibbles.rs').read_text().replace('//!', '//')
    if arm == "pairs":
        # Use exactly the same dictionary and evacuation as nib.
        start = t.index("#[inline(always)]\nfn store(")
        dictionary = t[t.index("struct Dictionary<"):t.index("impl Dictionary<")]
        pair = (P / "pairs.rs").read_text().replace("//!", "//")
        tail = t.index("impl Arena {", start)
        t = t[:start] + dictionary + pair + "\n" + t[tail:]
    page.write_text(t)


def meter(src, arm):
    page = src / "open" / ("packed_quantum_v4.rs" if arm == "pq" else "out_tail_tour.rs")
    t = page.read_text()
    start = t.index('        let m = links.len();')
    m = t.index('        let Some((path, num_pages)) = phase1 else {', start)
    m = t.index('        };', m) + len('        };')
    end = t.index('\n    }', m)
    unit = 'PAGE_BYTES' if arm == "pq" else 'U16_PAGE_BYTES'
    t = (t[:start] + '        let measure = std::time::Instant::now();\n' +
         t[start:m] + '\n        let split = measure.elapsed();\n        let result = {' +
         t[m:end] + '\n        };\n' +
         '        let finish = measure.elapsed();\n' +
         '        eprintln!("meter\\t{m}\\t{num_pages}\\t{}\\t{}\\t{}", num_pages * ' +
         unit + ', split.as_nanos(), (finish - split).as_nanos());\n        result' + t[end:])
    page.write_text(t)


def stage(name, arm, mode, instrument, tests=False):
    dest = OUT / name
    files = ["src"]
    if tests:
        files.extend(["Cargo.toml", "Cargo.lock", "tests", "examples", "benches", "README.md"])
    extract(BASE, dest, *files)
    src = dest / "src"
    lib = src / "lib.rs"
    text = lib.read_text()
    if mode == "direct":
        text = replace(text, "    parallel::pool_workers_here(threads, Kernels::detect())?;\n", "")
    if instrument in ("oracle", "route", "meter"):
        text = replace(text, "if let Some((out, _)) = decode_parallel_direct(data, threads) {",
                       'if let Some((out, w)) = decode_parallel_direct(data, threads) {\n'
                       '        eprintln!("placed\\t{w}\\t{}", out.len());')
    lib.write_text(text)
    if arm == "b3":
        probes = pathlib.Path("research/composition-probes")
        extract(BASE, dest, str(probes / "cross-stage-whole-output-survival/stage.py"),
                str(probes / "width-stratified-swar-osf-spell/ws_b3movups.rs"))
        mod = module(dest / probes / "cross-stage-whole-output-survival/stage.py")
        mod.patch_c_and_e(src, False, True)
    if arm == "pq":
        clean = module(P.parent / "stage_confirm.py")
        raw = (P.parent / "src/packed_quantum_v4.rs").read_bytes()
        assert hashlib.sha256(raw).hexdigest() == V4_SHA256
        clean_text = clean.strip_timers_from_v4(raw.decode())
        assert "probe_mode" not in clean_text
        (src / "open/packed_quantum_v4.rs").write_text(clean_text)
    if arm in ("nib", "pairs"):
        nibbles(src, arm)
    path = src / "open.rs"
    text = path.read_text()
    if arm == "pq":
        text = replace(text, "mod out_tail_tour;", "mod packed_quantum_v4;")
        text = replace(text, "tour: out_tail_tour::Arena,", "tour: packed_quantum_v4::PackedQuantumV4Arena,")
        text = replace(text, "if self.tour.try_walk(", "if self.tour.try_walk::<true, true>(")
    if instrument == "oracle":
        assert arm == "stock"
        shutil.copy2(P / "oracle.rs", src / "open/oracle.rs")
        text = replace(text, "mod out_tail_tour;", "mod out_tail_tour;\nmod oracle;")
        text = replace(text, "        if self.tour.try_walk(",
                       "        let oracle = oracle::check(self, m, mark, bits);\n        if self.tour.try_walk(")
        text = replace(text, "        ) {\n            return;\n        }\n        let use_lanes",
                       '        ) {\n            if let Some(v) = oracle { assert!(&v == out); }\n'
                       '            return;\n        }\n        assert!(oracle.is_none());\n        let use_lanes')
    if instrument in ("meter", "route"):
        at = text.index("        if self.tour.try_walk")
        i = text.index("            return;\n        }", at)
        j = i + len("            return;\n        }")
        extra = '            eprintln!("b3\\t{}", self.strat.active);\n' if arm == 'b3' else ''
        text = (text[:i] + extra + '            eprintln!("tour\\t{m}\\t{n}");\n'
                '            return;\n        }\n        eprintln!("fallback\\t{m}\\t{n}");' + text[j:])
        if instrument == "meter":
            meter(src, arm)
    path.write_text(text)
    return dest


def build(folder, driver="decode.rs"):
    opt = ["--edition=2021", "-Copt-level=3", "-Ccodegen-units=1", "-Cdebuginfo=line-tables-only"]
    subprocess.run(["rustc", *opt, "--crate-type=rlib", "--crate-name=mibz2",
                    '--cfg=feature="out-scratch-flat"', "-Cembed-bitcode=yes",
                    "src/lib.rs", "-o", "libmibz2.rlib"], cwd=folder, check=True)
    subprocess.run(["rustc", *opt, "-Clto=fat", "--extern", "mibz2=libmibz2.rlib",
                    str(P / driver), "-o", "run"], cwd=folder, check=True)
    print(folder.name, hashlib.sha256((folder / "run").read_bytes()).hexdigest(), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("arms", nargs="+", choices=["stock", "b3", "pq", "nib", "pairs"])
    parser.add_argument("--mode", choices=["direct", "api"], default="direct")
    parser.add_argument("--instrument", choices=["plain", "oracle", "route", "meter"], default="plain")
    parser.add_argument("--tests", action="store_true")
    args = parser.parse_args()
    for arm in args.arms:
        root = stage(f"{arm}-{args.mode}-{args.instrument}", arm, args.mode, args.instrument, args.tests)
        if not args.tests:
            build(root)
