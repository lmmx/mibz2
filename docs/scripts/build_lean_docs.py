#!/usr/bin/env python3
"""Build Lean 4 API documentation for LeanBwt modules only via doc-gen4 Path B.

    python3 docs/scripts/build_lean_docs.py --out site/lean

Path B avoids Lake's recursive `LeanBwt:docs` facet (which would build HTML for all
of Mathlib, Batteries, Aesop, Qq, Init, Std, Lake, and Lean). Instead, it:

1. Builds a standalone `doc-gen4` executable matching `research/lean-bwt/lean-toolchain`
   in a cache directory (leaving `research/lean-bwt/lakefile.toml` untouched).
2. Builds `LeanBwt` (`lake exe cache get` if needed, then `lake build LeanBwt`).
3. Runs `doc-gen4 bibPrepass --none` and `doc-gen4 single` strictly on the `LeanBwt`
   modules, populating `.lake/build/api-docs.db`.
4. Seeds `.lake/build/api-docs.db` with Mathlib/Init/Std/Lean declaration-to-module
   mappings from Mathlib's online `declaration-data.bmp` index (trims `module_imports`
   to `LeanBwt*` only so `fromDb` renders HTML exclusively for the `LeanBwt` modules
   while linking every external type/theorem in their signatures).
5. Runs `doc-gen4 fromDb` targeting the `LeanBwt` modules only.
6. Rewrites non-`LeanBwt` relative doc links in the generated HTML to Mathlib's
   online docs (`https://leanprover-community.github.io/mathlib4_docs/`).
7. Copies the static HTML/CSS/JS/index output to `--out` (`site/lean`) and verifies
   that every Lean declaration cited by `stage-pages-data.json` has a matching anchor.
"""

from __future__ import annotations

import argparse
import gzip
import json
import os
import re
import shutil
import sqlite3
import subprocess
import sys
import time
import urllib.request
from html.parser import HTMLParser
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
LEAN_DIR = ROOT / "research" / "lean-bwt"
STAGE_DATA = ROOT / "research" / "cost-map" / "results" / "stage-pages-data.json"
REPO_BLOB_BASE = "https://github.com/lmmx/mibz2/blob/master/research/lean-bwt"
MATHLIB_DOCS_BASE = "https://leanprover-community.github.io/mathlib4_docs"
MATHLIB_INDEX_URL = f"{MATHLIB_DOCS_BASE}/declarations/declaration-data.bmp"

# Top-level module namespaces hosted on Mathlib's online doc-gen4 site.
EXTERNAL_ROOTS = (
    "Mathlib",
    "Init",
    "Std",
    "Lean",
    "Lake",
    "Batteries",
    "Aesop",
    "Qq",
    "Plausible",
    "ImportGraph",
    "ProofWidgets",
    "LeanSearchClient",
)

EXTERNAL_HREF_RE = re.compile(
    r'href="(?:\.\./|\./)*((?:' + "|".join(EXTERNAL_ROOTS) + r")/[^\"#]+\.html(?:#[^\"]*)?)\""
)


def read_toolchain_tag(lean_dir: Path = LEAN_DIR) -> str:
    """Extract the Lean release tag (e.g. `v4.37.1`) from `lean-toolchain`."""
    raw = (lean_dir / "lean-toolchain").read_text().strip()
    if ":" not in raw:
        raise ValueError(f"unexpected lean-toolchain format: {raw!r}")
    return raw.split(":", 1)[1].strip()


def discover_lean_modules(lean_dir: Path = LEAN_DIR) -> list[tuple[str, Path]]:
    """Return sorted `(module_name, relative_file)` pairs for `LeanBwt` and `LeanBwt.*`."""
    modules: list[tuple[str, Path]] = []
    root_file = lean_dir / "LeanBwt.lean"
    if root_file.exists():
        modules.append(("LeanBwt", Path("LeanBwt.lean")))
    sub_dir = lean_dir / "LeanBwt"
    if sub_dir.is_dir():
        for lean_file in sorted(sub_dir.rglob("*.lean")):
            rel = lean_file.relative_to(lean_dir)
            mod = ".".join(rel.with_suffix("").parts)
            modules.append((mod, rel))
    if not modules:
        raise FileNotFoundError(f"no LeanBwt modules found under {lean_dir}")
    return modules


def default_cache_root() -> Path:
    """Return cache directory under XDG_CACHE_HOME (or ~/.cache)/mibz2."""
    xdg = os.environ.get("XDG_CACHE_HOME")
    base = Path(xdg) if xdg else Path.home() / ".cache"
    return base / "mibz2"


def run(cmd: list[str], cwd: Path, env: dict[str, str] | None = None) -> None:
    """Run a subprocess, streaming output and failing loudly on non-zero exit."""
    print(f"+ ({cwd}) {' '.join(cmd)}", flush=True)
    subprocess.run(cmd, cwd=cwd, env=env, check=True)


def ensure_doc_gen4_binary(tag: str, cache_root: Path) -> Path:
    """Clone and compile standalone `doc-gen4` at `tag` if not already cached."""
    dg_dir = cache_root / f"doc-gen4-{tag}"
    dg_bin = dg_dir / ".lake" / "build" / "bin" / "doc-gen4"
    if dg_bin.exists():
        print(f"Using cached doc-gen4 binary: {dg_bin}", flush=True)
        return dg_bin

    cache_root.mkdir(parents=True, exist_ok=True)
    if not (dg_dir / ".git").exists():
        if dg_dir.exists():
            shutil.rmtree(dg_dir)
        run(
            [
                "git",
                "clone",
                "--depth",
                "1",
                "--branch",
                tag,
                "https://github.com/leanprover/doc-gen4.git",
                str(dg_dir),
            ],
            cwd=cache_root,
        )
    run(["lake", "build", "doc-gen4"], cwd=dg_dir)
    if not dg_bin.exists():
        raise FileNotFoundError(f"expected doc-gen4 binary at {dg_bin} after lake build")
    return dg_bin


def build_lean_bwt(lean_dir: Path = LEAN_DIR, skip_cache_get: bool = False) -> None:
    """Fetch Mathlib oleans (unless cached/skipped) and compile `LeanBwt`."""
    if not skip_cache_get:
        mathlib_olean_dir = (
            lean_dir / ".lake" / "packages" / "mathlib" / ".lake" / "build" / "lib" / "lean"
        )
        if not mathlib_olean_dir.exists() or not any(mathlib_olean_dir.rglob("*.olean")):
            run(["lake", "exe", "cache", "get"], cwd=lean_dir)
    run(["lake", "build", "LeanBwt"], cwd=lean_dir)


def fetch_mathlib_index(cache_path: Path, url: str = MATHLIB_INDEX_URL) -> dict[str, str]:
    """Download/load Mathlib's online declaration index and return `{decl_name: module_name}`."""
    raw_bytes: bytes | None = None
    if cache_path.exists() and cache_path.stat().st_size > 1024:
        print(f"Using cached Mathlib declaration index: {cache_path}", flush=True)
        raw_bytes = cache_path.read_bytes()
    else:
        cache_path.parent.mkdir(parents=True, exist_ok=True)
        last_err: Exception | None = None
        for attempt in range(1, 4):
            try:
                req = urllib.request.Request(
                    url,
                    headers={
                        "Accept-Encoding": "gzip",
                        "User-Agent": "mibz2-lean-docs-builder",
                    },
                )
                with urllib.request.urlopen(req, timeout=120) as resp:
                    data = resp.read()
                    if resp.headers.get("Content-Encoding") == "gzip" or data[:2] == b"\x1f\x8b":
                        data = gzip.decompress(data)
                tmp = cache_path.with_suffix(".tmp")
                tmp.write_bytes(data)
                tmp.replace(cache_path)
                raw_bytes = data
                print(
                    f"Downloaded Mathlib declaration index ({len(data) / 1e6:.1f} MB) -> {cache_path}",
                    flush=True,
                )
                break
            except OSError as exc:
                last_err = exc
                print(f"Attempt {attempt}/3 fetching {url} failed: {exc}", file=sys.stderr)
                if attempt < 3:
                    time.sleep(3 * attempt)
        if raw_bytes is None:
            raise RuntimeError(f"failed to fetch Mathlib declaration index from {url}: {last_err}")

    return parse_mathlib_index(json.loads(raw_bytes.decode("utf-8")))


def parse_mathlib_index(payload: dict) -> dict[str, str]:
    """Extract `{decl_name: module_name}` from a doc-gen4 `declaration-data.bmp` JSON payload."""
    decls = payload.get("declarations", {})
    mapping: dict[str, str] = {}
    for decl_name, info in decls.items():
        if decl_name == "LeanBwt" or decl_name.startswith("LeanBwt."):
            continue
        doc_link = info.get("docLink", "")
        # docLink looks like "./Mathlib/GroupTheory/Perm/Basic.html#Equiv.Perm"
        path_part = doc_link.split("#", 1)[0].lstrip("./")
        if not path_part.endswith(".html"):
            continue
        mod_path = path_part[: -len(".html")]
        root_ns = mod_path.split("/", 1)[0]
        if root_ns not in EXTERNAL_ROOTS:
            continue
        module_name = mod_path.replace("/", ".")
        mapping[decl_name] = module_name
    return mapping


def seed_mathlib_links_in_db(db_path: Path, external_decls: dict[str, str]) -> int:
    """Seed external declaration-to-module rows into `api-docs.db` while restricting imports to `LeanBwt*`.

    `doc-gen4 fromDb` builds its linking map (`linkCtx.name2ModIdx`) from `modules` + `name_info`,
    while rendering HTML exclusively for the transitive imports of the explicit module roots passed
    on the command line (`targetModules`). Deleting non-`LeanBwt` edges from `module_imports`
    keeps `targetModules` strictly equal to the `LeanBwt` modules while letting `doc-gen4` emit
    exact, type-checked links to Mathlib/Init/Std/Lean symbols in every signature.
    """
    conn = sqlite3.connect(str(db_path))
    try:
        cur = conn.cursor()
        # Keep only LeanBwt-internal import edges so fromDb never tries to loadModule on Mathlib.
        cur.execute(
            "DELETE FROM module_imports WHERE imported != 'LeanBwt' AND imported NOT LIKE 'LeanBwt.%'"
        )

        # Group external declarations by module so each gets a unique (module_name, position) PK.
        existing_mods = {row[0] for row in cur.execute("SELECT name FROM modules")}
        existing_names = {row[0] for row in cur.execute("SELECT name FROM name_info")}

        by_mod: dict[str, list[str]] = {}
        for decl_name, mod_name in external_decls.items():
            if decl_name in existing_names or mod_name in existing_mods:
                continue
            by_mod.setdefault(mod_name, []).append(decl_name)

        cur.executemany(
            "INSERT OR IGNORE INTO modules (name, source_url) VALUES (?, NULL)",
            ((mod_name,) for mod_name in by_mod),
        )
        rows = (
            (mod_name, pos, "def", decl_name, b"", 0, 0)
            for mod_name, names in by_mod.items()
            for pos, decl_name in enumerate(names)
        )
        cur.executemany(
            "INSERT OR IGNORE INTO name_info "
            "(module_name, position, kind, name, type, sorried, render) "
            "VALUES (?, ?, ?, ?, ?, ?, ?)",
            rows,
        )
        inserted = sum(len(v) for v in by_mod.values())
        conn.commit()
        return inserted
    finally:
        conn.close()


def rewrite_external_links(doc_dir: Path, mathlib_docs_base: str = MATHLIB_DOCS_BASE) -> int:
    """Rewrite non-`LeanBwt` relative doc links in generated HTML to Mathlib's online docs."""
    base = mathlib_docs_base.rstrip("/")
    total = 0

    def repl(match: re.Match[str]) -> str:
        nonlocal total
        total += 1
        return f'href="{base}/{match.group(1)}"'

    for html_file in sorted(doc_dir.rglob("*.html")):
        old = html_file.read_text(encoding="utf-8")
        new = EXTERNAL_HREF_RE.sub(repl, old)
        if new != old:
            html_file.write_text(new, encoding="utf-8")
    return total


class _IdCollector(HTMLParser):
    """Collect all HTML element `id` and `<a name>` attributes from a doc-gen4 page."""

    def __init__(self) -> None:
        super().__init__()
        self.ids: set[str] = set()

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        attr_map = dict(attrs)
        if attr_map.get("id"):
            self.ids.add(attr_map["id"])
        if tag == "a" and attr_map.get("name"):
            self.ids.add(attr_map["name"])


def verify_lean_docs(
    out_dir: Path,
    modules: list[tuple[str, Path]],
    stage_data_path: Path = STAGE_DATA,
    require_mathlib_links: bool = True,
) -> list[str]:
    """Verify Path B output: LeanBwt-only HTML, Mathlib links, and all stage-page anchors."""
    errors: list[str] = []
    if not (out_dir / "index.html").exists():
        errors.append(f"missing {out_dir / 'index.html'}")

    # Confirm no Mathlib/core HTML trees were emitted (Path B invariant).
    for ext_root in EXTERNAL_ROOTS:
        if (out_dir / ext_root).exists():
            errors.append(f"unexpected external doc directory emitted under {out_dir}: {ext_root}/")

    # Confirm every LeanBwt module HTML file exists and collect ids + external link count.
    ids_by_rel: dict[str, set[str]] = {}
    mathlib_link_count = 0
    for mod_name, rel_lean in modules:
        rel_html = rel_lean.with_suffix(".html").as_posix()
        html_path = out_dir / rel_html
        if not html_path.exists():
            errors.append(f"missing generated module HTML for {mod_name}: {html_path}")
            continue
        text = html_path.read_text(encoding="utf-8")
        mathlib_link_count += text.count(f'href="{MATHLIB_DOCS_BASE}/')
        # Ensure no unrewritten relative links to Mathlib/Init/Std/Lean remain.
        leftover = EXTERNAL_HREF_RE.findall(text)
        if leftover:
            errors.append(
                f"{rel_html}: {len(leftover)} unrewritten external links (e.g. {leftover[0]})"
            )
        collector = _IdCollector()
        collector.feed(text)
        ids_by_rel[rel_html] = collector.ids

    if require_mathlib_links and mathlib_link_count == 0:
        errors.append(
            f"expected Mathlib online doc links ({MATHLIB_DOCS_BASE}/...) in generated HTML, found 0"
        )

    # Confirm every Lean declaration linked by stage-pages-data.json has an anchor in out_dir.
    if stage_data_path.exists():
        meta = json.loads(stage_data_path.read_text(encoding="utf-8"))
        for st in meta.get("stages", []):
            for sym in st.get("lean_symbols", []):
                rel_lean_str = sym["file"].removeprefix("research/lean-bwt/")
                rel_html = Path(rel_lean_str).with_suffix(".html").as_posix()
                ids = ids_by_rel.get(rel_html)
                if ids is None:
                    errors.append(f"{st['id']}: stage Lean file not in generated docs: {rel_html}")
                elif sym["name"] not in ids:
                    errors.append(
                        f"{st['id']}: Lean declaration anchor #{sym['name']} not found in {rel_html}"
                    )

    return errors


def build_docs(
    out_dir: Path,
    lean_dir: Path = LEAN_DIR,
    cache_root: Path | None = None,
    map_mathlib: bool = True,
    skip_lake_build: bool = False,
    source_blob_base: str = REPO_BLOB_BASE,
) -> None:
    """Run the full doc-gen4 Path B pipeline and write static output to `out_dir`."""
    cache = cache_root or default_cache_root()
    tag = read_toolchain_tag(lean_dir)
    modules = discover_lean_modules(lean_dir)
    print(f"Building doc-gen4 Path B ({tag}) for {len(modules)} LeanBwt modules", flush=True)

    dg_bin = ensure_doc_gen4_binary(tag, cache)
    if not skip_lake_build:
        build_lean_bwt(lean_dir)

    build_dir = lean_dir / ".lake" / "build"
    db_name = "api-docs.db"
    db_path = build_dir / db_name
    doc_dir = build_dir / "doc"

    for stale in (db_path, Path(f"{db_path}-wal"), Path(f"{db_path}-shm")):
        if stale.exists():
            stale.unlink()
    if doc_dir.exists():
        shutil.rmtree(doc_dir)

    run(["lake", "env", str(dg_bin), "bibPrepass", "--none", "-b", ".lake/build"], cwd=lean_dir)
    for mod_name, rel_path in modules:
        src_uri = f"{source_blob_base}/{rel_path.as_posix()}"
        run(
            ["lake", "env", str(dg_bin), "single", "-b", ".lake/build", mod_name, db_name, src_uri],
            cwd=lean_dir,
        )

    if map_mathlib:
        index_cache = cache / f"mathlib4-declaration-data-{tag}.json"
        external_decls = fetch_mathlib_index(index_cache)
        seeded = seed_mathlib_links_in_db(db_path, external_decls)
        print(
            f"Seeded {seeded:,} external Mathlib/core declarations into {db_path.name}", flush=True
        )
    else:
        # Still trim non-LeanBwt imports so fromDb targets only LeanBwt modules.
        seed_mathlib_links_in_db(db_path, {})

    mod_names = [m for m, _ in modules]
    run(
        [
            "lake",
            "env",
            str(dg_bin),
            "fromDb",
            "-b",
            ".lake/build",
            f".lake/build/{db_name}",
            *mod_names,
        ],
        cwd=lean_dir,
    )

    if map_mathlib:
        rewritten = rewrite_external_links(doc_dir)
        print(f"Rewrote {rewritten:,} Mathlib/core links to {MATHLIB_DOCS_BASE}/", flush=True)

    if out_dir.exists():
        shutil.rmtree(out_dir)
    out_dir.parent.mkdir(parents=True, exist_ok=True)
    shutil.copytree(doc_dir, out_dir)

    errors = verify_lean_docs(out_dir, modules, require_mathlib_links=map_mathlib)
    if errors:
        for err in errors:
            print(f"error: {err}", file=sys.stderr)
        raise SystemExit(1)

    total_bytes = sum(p.stat().st_size for p in out_dir.rglob("*") if p.is_file())
    print(
        f"OK: wrote {len(modules)} LeanBwt doc-gen4 modules to {out_dir} "
        f"({total_bytes / 1024:.1f} KiB total).",
        flush=True,
    )


def main() -> int:
    """CLI entry point for building or verifying LeanBwt doc-gen4 Path B output."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--out",
        type=Path,
        default=ROOT / "site" / "lean",
        help="Output directory for generated LeanBwt HTML docs (default: site/lean).",
    )
    parser.add_argument(
        "--cache-dir",
        type=Path,
        default=None,
        help="Cache directory for doc-gen4 binary and Mathlib declaration index.",
    )
    parser.add_argument(
        "--no-mathlib-map",
        action="store_true",
        help="Skip fetching Mathlib online declaration index (offline mode).",
    )
    parser.add_argument(
        "--skip-lake-build",
        action="store_true",
        help="Skip `lake build LeanBwt` (assume oleans are already built).",
    )
    parser.add_argument(
        "--verify-only",
        action="store_true",
        help="Only verify an already-built --out directory without rebuilding.",
    )
    args = parser.parse_args()

    if args.verify_only:
        modules = discover_lean_modules()
        errors = verify_lean_docs(args.out, modules, require_mathlib_links=not args.no_mathlib_map)
        if errors:
            for err in errors:
                print(f"error: {err}", file=sys.stderr)
            return 1
        print(f"OK: verified {len(modules)} LeanBwt doc-gen4 modules in {args.out}.")
        return 0

    build_docs(
        out_dir=args.out,
        cache_root=args.cache_dir,
        map_mathlib=not args.no_mathlib_map,
        skip_lake_build=args.skip_lake_build,
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
