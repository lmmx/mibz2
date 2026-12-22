claim: release-0-5-35
by: release-0-5-35
outcome: partial
verdict: history-live
evidence: #3889 (merge decf98cf), Documentation site run 51112988088 (deployed)

# 0.5.35 History live; the release-notes entry waits on Louis

The four 0.5.35 History records (#3889) deployed. On the live History page, in a fresh browser profile and in one whose stored state pointed every view at 0.5.33, each view opens on 0.5.35 against 0.5.34: Release scaling, Whole-output decode_parallel, Whole-output ×4 and In-memory reader. The ×4 view reads "0.5.35 · 6.085 GB/s at 10 threads · 6.079 GB/s at 20 threads" (0.5.34: 5.84).

Open: #3885, the CHANGELOG and GitHub-release entry for #3858's kernels, was closed by Louis at 13:09Z without comment. The generated 0.5.35 section names only #3873, and the 0.5.35-published delta's line "#3885 adds the entry" no longer holds. The claim's `needs_louis` asks how he wants it handled. Everything else in RELEASING §4 and §5 is done.
