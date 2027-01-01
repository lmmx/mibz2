# The docs toolchain, pinned as in .github/workflows/site.yml (change both together).
docs_with := "--with zensical==0.0.71 --with mkdocstrings-python==2.0.9 --with ruff==0.17.1"

# The benchmark pages' data, from the bench-results branch (git fetch origin bench-results),
# and each release's notes and posts, from CHANGELOG.md and the posts' front matter
docs-bench:
   python3 docs/scripts/bench_history.py
   python3 docs/scripts/bench_release_scaling.py
   python3 docs/scripts/bench_competitors.py
   python3 docs/scripts/release_notes.py
   python3 docs/scripts/performance_model.py

# Build the site, serve it and rebuild on change
docs-serve: docs-bench
   uv run --no-project -p 3.13 {{docs_with}} zensical serve

# A clean, strict build into site/
docs-build: docs-bench
   uv run --no-project -p 3.13 {{docs_with}} zensical build --clean --strict

# The build, the site checks and the examples in the pages
docs-check: docs-build
   python3 docs/scripts/render_stages.py --check
   python3 docs/scripts/test_render_stages.py
   python3 docs/scripts/test_build_lean_docs.py
   python3 docs/scripts/test_performance_model.py
   uv run --no-project -p 3.13 python docs/scripts/check_site.py
   uv run --no-project -p 3.13 python docs/scripts/check_render.py
   uv run pytest docs/site

# Build LeanBwt-only API docs into site/lean/ via doc-gen4 Path B
docs-lean:
   python3 docs/scripts/build_lean_docs.py --out site/lean

# Open the pages changed since BASE in Chromium: checks, and screenshots in site-shots/
docs-look BASE="origin/master": docs-build
   uv run --no-project -p 3.13 --with playwright==1.56.0 python docs/scripts/look_pages.py --changed {{BASE}}
