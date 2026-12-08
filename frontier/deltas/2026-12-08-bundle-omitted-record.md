claim: none
by: claude-code
outcome: done
evidence: bench/test_submit.py (two new BundleRecordsCommit tests); a local 50 MiB file bundled and recorded

**What was asked:** nothing directly; the pool concurrency sweep readback (#2862) found its bundle without raw_runs.jsonl.
**What I found:** bench/bundle.sh leaves out files of 50 MB or more without a word, so a reader cannot tell a missing raw file from one never written, and the frozen scorer could not be rerun from the archive.
**What changed:** bundle.sh now names each file it leaves out, with its size and SHA-256, in DIR/bundle-omitted.txt (inside the bundle), and warns on stderr. Nothing else in the bundle changes; the 50 MB limit stands.
**What's next:** a recipe whose raw rows may pass 50 MB should write them compressed or split, so the frozen scorer can be rerun from the bundle.
**Caveats:** the record does not recover the omitted file; a recovered copy can now be checked against its hash.
