"""Generate and cache 233-block Open Wikidata input dumps for copied-kernel harnesses.

Supported dump kinds:
- ``elim-screen``: ``elim.dump`` captured from commit ``ebe048eaf6`` using
  ``research/explorations/instruction-count-ideation/census.patch`` and ``census/``.
- ``spell-screen``: ``prog.dump`` (``Program::emit`` inputs via ``decode_parallel``) and
  ``tour.dump`` (``Arena::spell_direct_no_settle`` inputs via single-thread ``decode``)
  captured from a throwaway worktree of the current checkout (zero modifications to the
  working tree).

All dumps are cached under ``${XDG_CACHE_HOME:-~/.cache}/mibz2/kernel-bench/<corpus_sha12>/``
and written atomically with metadata so repeated batches reuse them in < 1 second.
"""

from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

CORPUS_DEFAULT = "corpora/wikidata.bz2"
CORPUS_SHA_DEFAULT = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
ELIM_CAPTURE_PIN = "ebe048eaf67070b6c613104c51245b9b4958e360"
EXPECTED_OPEN_BLOCKS = 233


class DumpError(ValueError):
    pass


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def cache_root(corpus_sha: str) -> Path:
    xdg = os.environ.get("XDG_CACHE_HOME", "")
    base = Path(xdg) if xdg.startswith("/") else Path.home() / ".cache"
    d = base / "mibz2" / "kernel-bench" / corpus_sha[:12]
    d.mkdir(parents=True, exist_ok=True)
    return d


def ensure_corpus(repo_root: Path, rel_path: str, expected_sha: str) -> Path:
    """Verify the pinned Wikidata corpus exists, building it from bench-data if missing."""
    corpus = repo_root / rel_path
    if corpus.is_file() and sha256_file(corpus) == expected_sha:
        return corpus
    wjson = repo_root / "bench" / "wikidata.json"
    if not wjson.is_file():
        raise DumpError(f"corpus {rel_path} missing and bench/wikidata.json unavailable")
    wdir = json.loads(wjson.read_text())["windows_dir"]
    wpath = repo_root / wdir
    if not list(wpath.glob("*.bin")):
        subprocess.run(
            ["git", "fetch", "-q", "origin", "bench-data:refs/remotes/origin/bench-data"],
            cwd=repo_root,
            check=False,
        )
        arch = subprocess.run(
            ["git", "archive", "origin/bench-data", wdir],
            cwd=repo_root,
            capture_output=True,
            check=True,
        )
        subprocess.run(["tar", "-x"], cwd=repo_root, input=arch.stdout, check=True)
    env = {
        k: v
        for k, v in os.environ.items()
        if k not in ("CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR")
    }
    subprocess.run(
        ["cargo", "build", "-q", "--release", "--example", "windows"],
        cwd=repo_root,
        env=env,
        check=True,
    )
    corpus.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(
        [
            "python3",
            "bench/wikidata.py",
            "build",
            "bench/wikidata.json",
            wdir,
            "target/release/examples/windows",
            str(corpus),
        ],
        cwd=repo_root,
        check=True,
    )
    if not corpus.is_file() or sha256_file(corpus) != expected_sha:
        raise DumpError(f"corpus {rel_path} SHA-256 mismatch after build")
    return corpus


def _ensure_commit(repo_root: Path, sha: str, ref_hint: str | None = None) -> None:
    chk = subprocess.run(
        ["git", "cat-file", "-e", f"{sha}^{{commit}}"],
        cwd=repo_root,
        capture_output=True,
    )
    if chk.returncode == 0:
        return
    fetch_args = ["git", "fetch", "-q", "origin"]
    if ref_hint:
        fetch_args.append(ref_hint)
    else:
        fetch_args.append(sha)
    subprocess.run(fetch_args, cwd=repo_root, check=False)
    chk2 = subprocess.run(
        ["git", "cat-file", "-e", f"{sha}^{{commit}}"],
        cwd=repo_root,
        capture_output=True,
    )
    if chk2.returncode != 0:
        raise DumpError(f"commit {sha} not available in repository")


def _clean_env() -> dict[str, str]:
    return {
        k: v
        for k, v in os.environ.items()
        if k not in ("RUSTFLAGS", "CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR")
    }


def _count_elim_blocks(dump_path: Path) -> int:
    data = dump_path.read_bytes()
    i = 0
    n = 0
    while i + 20 <= len(data):
        stride = int.from_bytes(data[i : i + 4], "little")
        nodes = int.from_bytes(data[i + 4 : i + 8], "little")
        i += 20 + stride * nodes * 4
        n += 1
    if i != len(data):
        raise DumpError(f"elim.dump truncated/corrupt at byte {i} of {len(data)}")
    return n


_ELIM_HOOK = """
        if let Ok(path) = std::env::var("KERNEL_BENCH_ELIM_DUMP") {
            use std::io::Write;
            let words = L::STRIDE * e.nodes as usize;
            let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path).unwrap();
            let hdr = [L::STRIDE as u32, e.nodes, n, e.tape.v.len() as u32, (widest > CERTIFIED_WIDTH) as u32];
            for h in hdr { f.write_all(&h.to_le_bytes()).unwrap(); }
            for w in &e.a[..words] { f.write_all(&w.to_le_bytes()).unwrap(); }
        }
"""


def ensure_elim_dump(
    repo_root: Path,
    corpus: Path,
    corpus_sha: str,
    capture_pin: str,
    expected_blocks: int = EXPECTED_OPEN_BLOCKS,
) -> dict:
    """Ensure cached elim.dump (233 Open Wikidata blocks) exists and return its path & metadata."""
    cdir = cache_root(corpus_sha)
    dump_path = cdir / "elim.dump"
    meta_path = cdir / "elim.dump.json"
    if dump_path.is_file() and meta_path.is_file():
        try:
            meta = json.loads(meta_path.read_text())
            if (
                meta.get("corpus_sha256") == corpus_sha
                and meta.get("blocks") == expected_blocks
                and meta.get("sha256") == sha256_file(dump_path)
            ):
                return {"path": str(dump_path), **meta}
        except (ValueError, OSError):
            pass

    _ensure_commit(repo_root, capture_pin)
    with tempfile.TemporaryDirectory(prefix="mibz2-elim-dump-") as tmp_s:
        tmp = Path(tmp_s)
        wt = tmp / "wt"
        td = tmp / "target"
        subprocess.run(
            ["git", "worktree", "add", "-q", "--detach", str(wt), capture_pin],
            cwd=repo_root,
            check=True,
        )
        try:
            osf = wt / "src" / "open" / "endpoint" / "out_scratch_flat.rs"
            txt = osf.read_text()
            anchor = (
                "        let (mut remaining, mut steps) = (n, 0);\n"
                "        let spirals = widest > CERTIFIED_WIDTH;\n"
                "        stats.spirals = spirals;\n"
                "        if spirals {"
            )
            if anchor not in txt:
                raise DumpError("cannot find FlatSliceElim anchor in out_scratch_flat.rs")
            osf.write_text(txt.replace(anchor, _ELIM_HOOK + "\n" + anchor, 1))
            ex_path = wt / "examples" / "kernel_bench_elim_capture.rs"
            ex_path.write_text(
                "fn main() {\n"
                "    let data = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();\n"
                "    let out = mibz2::decode(&data).unwrap();\n"
                '    eprintln!("captured elim: {} decoded bytes", out.len());\n'
                "}\n"
            )
            env = {**_clean_env(), "CARGO_TARGET_DIR": str(td)}
            subprocess.run(
                ["cargo", "build", "-q", "--release", "--example", "kernel_bench_elim_capture"],
                cwd=wt,
                env=env,
                check=True,
            )
            bin_path = td / "release" / "examples" / "kernel_bench_elim_capture"
            tmp_dump = cdir / f"elim.dump.tmp.{os.getpid()}"
            tmp_dump.unlink(missing_ok=True)
            subprocess.run(
                [str(bin_path), str(corpus)],
                env={**os.environ, "KERNEL_BENCH_ELIM_DUMP": str(tmp_dump)},
                check=True,
            )
            blocks = _count_elim_blocks(tmp_dump)
            if blocks != expected_blocks:
                tmp_dump.unlink(missing_ok=True)
                raise DumpError(f"elim.dump produced {blocks} blocks, expected {expected_blocks}")
            digest = sha256_file(tmp_dump)
            tmp_dump.replace(dump_path)
            meta = {
                "kind": "elim-screen",
                "corpus_sha256": corpus_sha,
                "capture_pin": capture_pin,
                "blocks": blocks,
                "bytes": dump_path.stat().st_size,
                "sha256": digest,
            }
            meta_tmp = cdir / f"elim.dump.json.tmp.{os.getpid()}"
            meta_tmp.write_text(json.dumps(meta, indent=2, sort_keys=True) + "\n")
            meta_tmp.replace(meta_path)
            return {"path": str(dump_path), **meta}
        finally:
            subprocess.run(
                ["git", "worktree", "remove", "--force", str(wt)],
                cwd=repo_root,
                capture_output=True,
            )


_PROG_HOOK = """
        if let Ok(dump_path) = std::env::var("KERNEL_BENCH_PROG_DUMP") {
            use std::io::Write;
            static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
            let _g = LOCK.lock().unwrap();
            let mut f = std::fs::OpenOptions::new().create(true).append(true).open(dump_path).unwrap();
            f.write_all(&(self.len as u32).to_le_bytes()).unwrap();
            f.write_all(&(scratch.len() as u32).to_le_bytes()).unwrap();
            f.write_all(scratch).unwrap();
            f.write_all(&(self.segments.len() as u32).to_le_bytes()).unwrap();
            for &(a, b, c) in &self.segments {
                f.write_all(&a.to_le_bytes()).unwrap();
                f.write_all(&b.to_le_bytes()).unwrap();
                f.write_all(&c.to_le_bytes()).unwrap();
            }
            f.write_all(&(self.arena.next_page.len() as u32).to_le_bytes()).unwrap();
            for &np in &self.arena.next_page { f.write_all(&np.to_le_bytes()).unwrap(); }
            f.write_all(&(self.slots.len() as u32).to_le_bytes()).unwrap();
            for s in &self.slots { f.write_all(s).unwrap(); }
            f.write_all(&(self.widths.len() as u32).to_le_bytes()).unwrap();
            f.write_all(&self.widths).unwrap();
            f.write_all(&(self.long.len() as u32).to_le_bytes()).unwrap();
            f.write_all(&self.long).unwrap();
        }
"""

_TOUR_HOOK = """
        if let Ok(dump_path) = std::env::var("KERNEL_BENCH_TOUR_DUMP") {
            use std::io::Write;
            let mut f = std::fs::OpenOptions::new().create(true).append(true).open(dump_path).unwrap();
            f.write_all(&(n as u32).to_le_bytes()).unwrap();
            f.write_all(&(safe_top as u32).to_le_bytes()).unwrap();
            f.write_all(&(links.len() as u32).to_le_bytes()).unwrap();
            for &x in path { f.write_all(&(x as u32).to_le_bytes()).unwrap(); }
            for &x in seg_head { f.write_all(&x.to_le_bytes()).unwrap(); }
            for &x in seg_tail { f.write_all(&x.to_le_bytes()).unwrap(); }
            for &x in seg_tail_len { f.write_all(&x.to_le_bytes()).unwrap(); }
            f.write_all(&(self.next_page.len() as u32).to_le_bytes()).unwrap();
            for &x in &self.next_page { f.write_all(&x.to_le_bytes()).unwrap(); }
            let tail_pages = &out[safe_top..n];
            f.write_all(&(tail_pages.len() as u32).to_le_bytes()).unwrap();
            f.write_all(tail_pages).unwrap();
            f.write_all(&(slots.len() as u32).to_le_bytes()).unwrap();
            for s in slots { f.write_all(s).unwrap(); }
            f.write_all(&(widths.len() as u32).to_le_bytes()).unwrap();
            f.write_all(widths).unwrap();
            f.write_all(&(long.len() as u32).to_le_bytes()).unwrap();
            f.write_all(long).unwrap();
        }
"""

_SPELL_CAPTURE_EXAMPLE = """
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = &args[1];
    let data = std::fs::read(&args[2]).expect("read corpus");
    let out = match mode.as_str() {
        "prog" => mibz2::kernel_bench_capture_prog(&data),
        "tour" => mibz2::decode(&data).expect("decode"),
        other => panic!("unknown mode {other}"),
    };
    eprintln!("captured {mode}: {} decoded bytes", out.len());
}
"""


def _count_prog_blocks(path: Path) -> int:
    d = path.read_bytes()
    i = 0
    n = 0

    def u32():
        nonlocal i
        v = int.from_bytes(d[i : i + 4], "little")
        i += 4
        return v

    while i < len(d):
        _len = u32()
        slen = u32()
        i += slen
        nseg = u32()
        i += nseg * 6
        np = u32()
        i += np * 2
        nslots = u32()
        i += nslots * 16
        nw = u32()
        i += nw
        nl = u32()
        i += nl
        n += 1
    if i != len(d):
        raise DumpError(f"prog.dump truncated/corrupt at {i}/{len(d)}")
    return n


def _count_tour_blocks(path: Path) -> int:
    d = path.read_bytes()
    i = 0
    n = 0

    def u32():
        nonlocal i
        v = int.from_bytes(d[i : i + 4], "little")
        i += 4
        return v

    while i < len(d):
        _n = u32()
        _st = u32()
        _ll = u32()
        i += 96 * 4 + 96 * 2 * 3
        np = u32()
        i += np * 2
        tlen = u32()
        i += tlen
        nslots = u32()
        i += nslots * 16
        nw = u32()
        i += nw
        nl = u32()
        i += nl
        n += 1
    if i != len(d):
        raise DumpError(f"tour.dump truncated/corrupt at {i}/{len(d)}")
    return n


def ensure_spell_dumps(
    repo_root: Path,
    corpus: Path,
    corpus_sha: str,
    capture_pin: str,
    expected_blocks: int = EXPECTED_OPEN_BLOCKS,
) -> dict:
    """Ensure cached prog.dump and tour.dump (233 Open Wikidata blocks) exist."""
    cdir = cache_root(corpus_sha)
    prog_path = cdir / "prog.dump"
    tour_path = cdir / "tour.dump"
    meta_path = cdir / "spell.dump.json"
    if prog_path.is_file() and tour_path.is_file() and meta_path.is_file():
        try:
            meta = json.loads(meta_path.read_text())
            if (
                meta.get("corpus_sha256") == corpus_sha
                and meta.get("prog_blocks") == expected_blocks
                and meta.get("tour_blocks") == expected_blocks
                and meta.get("prog_sha256") == sha256_file(prog_path)
                and meta.get("tour_sha256") == sha256_file(tour_path)
            ):
                return {"prog_path": str(prog_path), "tour_path": str(tour_path), **meta}
        except (ValueError, OSError):
            pass

    _ensure_commit(repo_root, capture_pin)
    with tempfile.TemporaryDirectory(prefix="mibz2-spell-dump-") as tmp_s:
        tmp = Path(tmp_s)
        wt = tmp / "wt"
        td = tmp / "target"
        subprocess.run(
            ["git", "worktree", "add", "-q", "--detach", str(wt), capture_pin],
            cwd=repo_root,
            check=True,
        )
        try:
            lib_rs = wt / "src" / "lib.rs"
            lib_rs.write_text(
                lib_rs.read_text()
                + "\n#[doc(hidden)]\npub fn kernel_bench_capture_prog(data: &[u8]) -> Vec<u8> {\n"
                + "    placed::contiguous::budget::attempt_budget(data, 4, placed::contiguous::MAX_OUTPUT)\n"
                + '        .expect("contiguous route").0\n'
                + "}\n"
            )

            prog_rs = wt / "src" / "open" / "out_tail_tour" / "program.rs"
            ptxt = prog_rs.read_text()
            anchor_p = "fn emit(&self, scratch: &[u8], dst: &mut [u8], k: Kernels) -> Option<u32> {"
            if anchor_p not in ptxt:
                raise DumpError("cannot find Program::emit anchor for prog.dump capture")
            prog_rs.write_text(ptxt.replace(anchor_p, anchor_p + _PROG_HOOK, 1))

            tour_rs = wt / "src" / "open" / "out_tail_tour.rs"
            ttxt = tour_rs.read_text()
            anchor_t = (
                "        let mut d = 0usize;\n        for (idx, &seg) in path.iter().enumerate() {"
            )
            if anchor_t not in ttxt:
                raise DumpError("cannot find spell_direct_no_settle anchor for tour.dump capture")
            tour_rs.write_text(ttxt.replace(anchor_t, _TOUR_HOOK + "\n" + anchor_t, 1))

            ex_path = wt / "examples" / "kernel_bench_spell_capture.rs"
            ex_path.write_text(_SPELL_CAPTURE_EXAMPLE)

            env = {**_clean_env(), "CARGO_TARGET_DIR": str(td)}
            subprocess.run(
                ["cargo", "build", "-q", "--release", "--example", "kernel_bench_spell_capture"],
                cwd=wt,
                env=env,
                check=True,
            )
            bin_path = td / "release" / "examples" / "kernel_bench_spell_capture"
            tmp_prog = cdir / f"prog.dump.tmp.{os.getpid()}"
            tmp_tour = cdir / f"tour.dump.tmp.{os.getpid()}"
            tmp_prog.unlink(missing_ok=True)
            tmp_tour.unlink(missing_ok=True)

            # Use 1-worker decode_parallel? Wait: decode_parallel(data, 1) may use single-thread path,
            # so use 2 workers with deterministic single-block-append or lock?
            # Actually decode_parallel calls Program::emit on the single consumer/assembly thread!
            subprocess.run(
                [str(bin_path), "prog", str(corpus)],
                env={**os.environ, "KERNEL_BENCH_PROG_DUMP": str(tmp_prog)},
                check=True,
            )
            subprocess.run(
                [str(bin_path), "tour", str(corpus)],
                env={**os.environ, "KERNEL_BENCH_TOUR_DUMP": str(tmp_tour)},
                check=True,
            )
            pb = _count_prog_blocks(tmp_prog)
            tb = _count_tour_blocks(tmp_tour)
            if pb != expected_blocks or tb != expected_blocks:
                tmp_prog.unlink(missing_ok=True)
                tmp_tour.unlink(missing_ok=True)
                raise DumpError(
                    f"spell dumps produced prog={pb} tour={tb} blocks, expected {expected_blocks}"
                )
            p_sha = sha256_file(tmp_prog)
            t_sha = sha256_file(tmp_tour)
            tmp_prog.replace(prog_path)
            tmp_tour.replace(tour_path)
            meta = {
                "kind": "spell-screen",
                "corpus_sha256": corpus_sha,
                "capture_pin": capture_pin,
                "prog_blocks": pb,
                "tour_blocks": tb,
                "prog_bytes": prog_path.stat().st_size,
                "tour_bytes": tour_path.stat().st_size,
                "prog_sha256": p_sha,
                "tour_sha256": t_sha,
            }
            meta_tmp = cdir / f"spell.dump.json.tmp.{os.getpid()}"
            meta_tmp.write_text(json.dumps(meta, indent=2, sort_keys=True) + "\n")
            meta_tmp.replace(meta_path)
            return {"prog_path": str(prog_path), "tour_path": str(tour_path), **meta}
        finally:
            subprocess.run(
                ["git", "worktree", "remove", "--force", str(wt)],
                cwd=repo_root,
                capture_output=True,
            )
