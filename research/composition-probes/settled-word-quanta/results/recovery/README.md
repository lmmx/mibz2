# Recovery files

These are the original research records available at the stop.
The result directories and the append-only [log](../../LOG.md)
identify the authoritative decisions. Earlier negative and
partial trials remain in the archive for inspection. No raw
table alone establishes a speed or correctness verdict.

* [patches.tar.gz](patches.tar.gz) contains 28 candidate and two
  control overlays exported from the existing unobserved scratch
  trees. The top-level SHA names the source commit to which each
  patch applies. They include the scratch driver, Cargo.toml,
  Cargo.lock and changed or added source. The additional original
  F14 source diff records the local comparison with absolute
  scratch prefixes. Use the review pin for its actual protocol.
* [counters.tar.gz](counters.tar.gz) preserves per-stream, per-block
  and mutated-case tables, exact transcripts, reservation and
  admission tables, and per-Program deltas for F32 and F35.
  F35 has only the two finished Many D verification witnesses.
* [logs.tar.gz](logs.tar.gz) retains compiler and verification
  output, assertion runs and disassemblies. Cargo and test runner
  duration messages are incidental. No decoder performance result
  was derived from them. See [the interruption note](../f35/interrupted/README.md).
* Each archive has a SHA-256 member list. [archives.sha256](archives.sha256)
  identifies the compressed files. Identical files are stored as
  hard links. Extract into an empty directory and **copy** any
  inputs needed for a replay into a different working directory.
  Editing in place can change other archived copies.

```sh
p=research/composition-probes/settled-word-quanta
recovery="$PWD/$p/results/recovery"
saved=$(mktemp -d)
(cd "$recovery" && sha256sum -c archives.sha256)
for kind in counters logs patches; do
    mkdir "$saved/$kind"
    tar -xzf "$recovery/$kind.tar.gz" -C "$saved/$kind"
    (cd "$saved/$kind" && sha256sum --quiet -c "$recovery/$kind.sha256")
done
```

The archives intentionally exclude executables, dependency caches,
reconstructed input and output streams and bulky diagnostic page,
sample and edit tapes. Regenerate them from pinned source and bench
objects when needed. There is no persisted decoder index.
See [the handoff](../../HANDOFF.md) for entry points.
