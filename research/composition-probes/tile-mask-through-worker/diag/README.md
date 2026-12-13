Untimed-decision diagnostic for attempt 2 (README.md). Same build as attempt 2 except the FFI is
diag_ffi.cpp, which after the timed receiver reruns on the same receipts: (i) recover2 with
the map stage replaced by zero-fill (flatten only; "second_recover_ns"), (ii) one popcount
pass over the receipts (the "longs" column is reused for its ns), then (iii) the real
receiver again. It also counts escapes, cuts and block ends at exit. Build from the
repository root (its rust-toolchain) after build.sh, with the -I paths of build.sh plus this
directory, compiling diag_ffi.cpp in place of through_ffi.cpp and diag_driver.rs in place of
through_driver.rs. Then: taskset -c 2 ./diagdrv time wiki.bz2 sssss
