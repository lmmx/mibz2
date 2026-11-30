#!/usr/bin/env bash
# One file to upload from a workstation run: DIR packed as DIR.tar.gz beside it, symbolic
# links (a shared corpus) and files over 50 MB left out, then its path and size printed.
# Every recipe that asks the user to upload results ends with it (CLAUDE.md, "Workstation
# recipes"). Under `just submit` (SUBMIT_BUNDLES set) it also appends the bundle's path to that
# file, which is how `just submit` knows which bundle the recipe made.
# It first records the toolchain the checkout selects (the one the recipe's builds used, from
# rust-toolchain.toml unless the recipe named another) in DIR/toolchain.txt, unless the recipe
# wrote one: `rustc -vV`, `cargo -V` and how rustup chose it. Best effort: a missing tool is
# recorded as missing, never a failed bundle.
# It also records the commit the run was made from, `git rev-parse HEAD` of the checkout the
# recipe ran in (the current directory), in DIR/commit.txt unless the recipe wrote one: the
# evidence sensor matches a bundle to its ready/<recipe> pin only through commit.txt,
# commits.txt or provenance.json (frontier.py `_bundle_inspect`), and a recipe that forgot it
# could never be matched (incident 2026-11-30T012600Z-656beb). Best effort too: outside a Git
# checkout nothing is written. A provenance file changes no measurement: it is written after
# the run, beside its results.
#   bash bench/bundle.sh target/team-size/20261106T100854Z
set -euo pipefail
dir=$(realpath "${1:?usage: bench/bundle.sh DIR}")
out="$dir.tar.gz"
if [ ! -e "$dir/commit.txt" ]; then
  head=$(git rev-parse --verify -q HEAD 2>/dev/null || true)
  if [[ $head =~ ^[0-9a-f]{40}$ ]]; then echo "$head" > "$dir/commit.txt"; fi
fi
if [ ! -e "$dir/toolchain.txt" ]; then
  # (RUSTUP_AUTO_INSTALL=0: recording a toolchain never downloads one)
  { RUSTUP_AUTO_INSTALL=0 rustc -vV; RUSTUP_AUTO_INSTALL=0 cargo -V
    echo "rustup: $(RUSTUP_AUTO_INSTALL=0 rustup show active-toolchain 2>&1)"; } > "$dir/toolchain.txt" 2>&1 || true
fi
( cd "$(dirname "$dir")" && find "$(basename "$dir")" -type f -size -50M -print0 \
  | tar --null -czf "$out.tmp" -T - )
mv "$out.tmp" "$out"
# (under `just submit`: the bundle's path for it to submit, so nothing else under target/ is
# ever taken for one, such as a tarball a recipe fetched)
[ -z "${SUBMIT_BUNDLES:-}" ] || realpath "$out" >> "$SUBMIT_BUNDLES"
echo
echo "Upload this one file: $(realpath "$out") ($(du -h "$out" | cut -f1))"
