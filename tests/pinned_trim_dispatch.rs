//! Record the default constructor under the workstation recipe's actual CPU affinity.
use mibz2::parallel::{Plan, SLOTS_PER_THREAD};
use mibz2::{Kernels, StreamDecoder};

#[test]
#[ignore = "the pinned trim workstation recipe supplies the affinity and requested thread count"]
fn pinned_trim_dispatch() {
    let threads: usize = std::env::var("MIBZ2_PROBE_THREADS")
        .expect("recipe must specify a thread count")
        .parse()
        .expect("requested thread count must be an integer");
    let plan = Plan::for_threads(threads);
    let dec = StreamDecoder::new(threads, threads * SLOTS_PER_THREAD, Kernels::detect());
    // Keep the record on its own line even when libtest prints the test name first.
    println!(
        "\ndispatch {plan:?} {} {} {}",
        dec.threads(),
        dec.window(),
        if dec.is_lazy() { "lazy" } else { "eager" }
    );
    dec.close();
    dec.join();
}
