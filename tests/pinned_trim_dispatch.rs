//! Emit the same real default-constructor observations on both revisions of the i9 run.
use mibz2::parallel::{with_machine, Machine, Plan, SLOTS_PER_THREAD};
use mibz2::{Kernels, StreamDecoder};

#[test]
fn pinned_trim_dispatch() {
    for threads in [4, 5, 6, 7, 8, 9, 10, 12, 16, 20] {
        for affinity in ["pinned", "unpinned"] {
            if affinity == "pinned" && threads > 10 {
                continue;
            }
            let machine = if affinity == "pinned" {
                Machine::pinned_i9(threads)
            } else {
                Machine::service_target()
            };
            with_machine(machine, || {
                let plan = Plan::for_threads(threads);
                let dec =
                    StreamDecoder::new(threads, threads * SLOTS_PER_THREAD, Kernels::detect());
                println!(
                    "dispatch {affinity} {threads} {plan:?} {} {} {}",
                    dec.threads(),
                    dec.window(),
                    if dec.is_lazy() { "lazy" } else { "eager" }
                );
                dec.close();
                dec.join();
            });
        }
    }
}
