claim: release-0-5-24-a6a
by: claude-code
outcome: partial
evidence: Deploy Release run 47791830785 (success; its own `release_preflight.py verify` passed at 4b8855f9); CI run 47792670229 on py-0.5.24 (a62c6de6): wheels and sdist published, `Publish crate` failed 413; PyPI 0.5.24 (5 wheels + sdist); crates.io max_version 0.5.23

**Published:** PyPI `mibz2` 0.5.24 has these files:
- cp310-abi3 wheels: manylinux x86_64, manylinux_2_28 aarch64, macOS x86_64, macOS arm64, Windows x64;
- the sdist.

The release commit is `a62c6de6` ("chore(release): bump -> v0.5.24", tag `py-0.5.24`). Its decoder is byte-identical to the gate-passed `fad4dc5a`: #2663's guarded A6a V2, without the reverted pinned-4 retune.

**Not published: crates.io.** `just publish-rust` (release-plz) got `413 Payload Too Large: max upload size is 10485760`. The package had grown to 14.2 MB:
- `research/pooled-division/corpora/*.bz2` (4.2 MB);
- `research/composition-probes/forward-slot4-parity-rescue-i9/corpora/text.bz2` (2.4 MB);
- `research/synthesis/interval-cut-position-census/data/*.xz` (1.6 MB);
- the whole of `frontier/`.

PR #2713 excludes `research/` (keeping the two sources `examples/ab.rs` includes) and `frontier/`, which gives a 2.1 MB package that passes `cargo package` verification.

**Blocked on the owner (needs_louis on the claim).** RELEASING §4.3's follow-up patch release would change `Cargo.toml` (the version bump and the exclude). `bench/release_preflight.py` fails closed on any `Cargo.toml` change, so the `fad4dc5a` receipt and the §5c recalibration both go stale for that candidate. Satisfying the tool would take a new recalibration and a new preflight. That recalibration would likely re-adopt the pinned-4 retune the gate has just rejected, so the loop does not converge. An exception to the §3.5 gate needs the owner (RELEASING §3.5, RULES D). The recommendation and the alternatives are on the claim.

**Done meanwhile:**
- §5 and §5a are queued at the tag commit `a62c6de6`: `ready/bench-release-scaling` and `ready/bench-crossover` are set (#2712).
- §6 (CHANGELOG notes, §5c verdict) follows once crates.io publication is settled.

**Incidents:** a publish failure caused by package size. Packaging had no size check.
**Utility:** 2 | PyPI users get the A6a V2 speedup now. The crates.io gap and its exact unblocking decision are recorded.
