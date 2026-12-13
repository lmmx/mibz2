# Why the process clock overran four CPUs

**A process CPU clock read while other threads are running can be stale by up to one scheduler tick per running thread.** The rendezvous clock control in #3151 opened on a stale read and closed on a fresh one. That accounts for its process clock exceeding four times wall in all 48 windows. The excess was a measurement boundary, not decoder service. [Frozen plan](PLAN.md) committed at `f7359ae9610be0f8da1b64bc197336d91c65797d`, rescue at `505c432991c70a81ba1b30414b8ed364d006d07d`, both before their runs. Local four-CPU VM, Linux 6.18, `CONFIG_HZ=250`, so one tick is 4 ms.

## Mechanism

Reading `CLOCK_PROCESS_CPUTIME_ID` sums each thread's accounted runtime and brings only the calling thread's up to date. A thread spinning on another CPU is accounted at ticks and scheduling events, so it can be up to one tick behind. Reading a thread's own `CLOCK_THREAD_CPUTIME_ID` brings that thread up to date. In [`clocks.cpp`](../line-rendezvous/clocks.cpp) every worker read its own thread clock just before the closing barrier, while the opening process read was taken with three workers spinning. The difference therefore gains between 0 and 3 ticks of runtime from before the window, averaging 1.5 ticks, which is 6 ms here. In #3151 the 48 excesses were 0.212 to 9.528 ms, median 4.660.

## Result

[`stale.cpp`](stale.cpp) interleaves three boundary treatments on four spinning threads in 19 ms windows with varied leads, 48 windows each.

| Arm | Opening | Closing | First run, process − 4·wall, ms | Rescue run, process − Σ thread, ms |
|---|---|---|---|---|
| A | stale | fresh | −2.409 … 11.799, median 5.983 | **0.040 … 11.847, median 4.914** |
| B | fresh | fresh | −3.974 … 0.931, median −0.204 | **0.010 … 0.389, median 0.013** |
| C | stale | stale | −12.801 … 2.995, 24 above and 24 below zero | not scored |

- **First rule, NOT SUPPORTED** ([outcome](first/outcome.txt)). Every-window bounds measured against 4 × wall failed in all three arms. 15 of the 16 out-of-bound A/B windows also had summed thread time below 99.2% of the summed spans, meaning a thread lost its CPU inside the window. That verdict is kept.
- **Frozen rescue, SUPPORTED** ([outcome](rescue/outcome.txt)). Subtracting the threads' own clocks over the same boundaries removes CPU that no thread received. A stays within three ticks, 12 ms. B never exceeds 0.389 ms. The post-rule look at first-run residuals is disclosed in the plan. Scored under the first rule, the rescue run again fails criteria 1 and 2 ([record](rescue/first-rule.txt)). Its thread time fell as low as 88.8% of span.

C is descriptive only. With both ends stale the error takes either sign, as predicted.

## Consequences

- **#3151.** The process-CPU samples cannot be repaired after the fact. Their boundaries did not record which threads were running. The README's caution stands, and the cause is now explained.
- **Rule for future probes.** A process CPU difference is trustworthy to within microseconds only when, at **both** ends, every thread is blocked, has exited, or has just read its own thread clock. Otherwise allow up to (running threads − 1) ticks of error at each end. The tick depends on the host kernel (`CONFIG_HZ`, or 1 ms at HZ=1000). On a 50 ms decode with ten threads at HZ=250 that is up to 36 ms.
- **[`deferred-placement`](../deferred-placement/PHYSICAL.md).** The driver samples the child's process clock from outside. In `loans.rs` the workers are spawned and joined inside each request, and the main thread blocks reading stdin between requests. Both ends are therefore close to fresh. The remaining error is at most one tick, from the child's main thread finishing its reply. Its CPU column stays descriptive, as registered.

## Reproduce

From the repository root, on Linux with four permitted CPUs and GCC OpenMP:

```sh
bash research/composition-probes/process-clock-staleness/run.sh /absolute/new/directory
python3 research/composition-probes/process-clock-staleness/score2.py /absolute/new/directory
```

`run.sh` prints the first rule's verdict and `score2.py` the rescue's. A VM under quota pressure can break the first rule, as it did here.
