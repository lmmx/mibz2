# decode_parallel on 1 to 7 threads: the whole-block pool into its own fresh output against the
# shipped route and the in-memory reader, pinned 1 to 5 and unpinned 2 to 7, with the routes it leaves
# alone as guards (investigation decoder-composition--decode-parallel-low-thread-pool; registration,
# rule and predictions research/composition-probes/decode-parallel-low-thread/README.md). Research:
# decides nothing in production by itself.
bench-decode-parallel-low-thread-i9:
    bash research/composition-probes/decode-parallel-low-thread/run.sh

validate-bench-decode-parallel-low-thread-i9:
    bash research/composition-probes/decode-parallel-low-thread/run.sh validate
