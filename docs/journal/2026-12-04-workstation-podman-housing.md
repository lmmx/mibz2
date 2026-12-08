# Workstation Podman housing — 4 December 2026

## Original assistant response

The following preserves the response to the owner's suggestion that shifting physical validation left warrants running the queue in Podman. Prose is verbatim; the visual diagram is transcribed as text. The original inline citation markers did not provide recoverable source URLs and are not treated as verified references.

Yes — I think there's a strong case for that, particularly now that physical experimentation is becoming part of ordinary exploratory research rather than just final validation.

But I would distinguish **containerising experimental execution** from containerising the entire workstation queue.

The queue runner is the trusted mechanism that controls access to your physical machine. The individual experiments are increasingly autonomous, agent-authored programs. Those are what I'd want to isolate.

## The execution boundary I'd introduce

```text
Autonomous research agents
Register experiments through the existing frontier
                  ↓
Your physical i9 workstation
  Existing trusted queue runner
  Scheduling, exact pins, budgets, receipts, evidence publication
                  ↓
  Rootless Podman container
  Isolated experimental execution
  Rust toolchain | Experimental code
  Read-only corpora | Writable results directory
                  ↓
  Physical CPU and memory
  Native execution, no guest virtual machine
```

This becomes particularly valuable for shifting validation left because you're exposing your workstation to a greater quantity and variety of experimental code, at an earlier stage of maturity.

## The benefits

- **Isolation:** experimental code cannot ordinarily access your personal files, GitHub credentials or unrelated repositories.
- **Reproducibility:** controlled toolchains, dependencies and execution environments.
- **Containment:** failed experiments can be terminated without leaving uncontrolled processes behind.
- **Resource control:** bounded memory, process counts and execution duration.
- **Portability:** the same experimental environment can run in cloud development environments and on your workstation.

## The important performance caveat

We must not inadvertently recreate the hardware miscalibration problem that motivated shifting validation left.

Podman uses the host Linux kernel, but cgroups, CPU affinity, filesystem layers and security restrictions can still affect measurements. Podman supports unrestricted CPU quota and explicit CPU placement.

I'd require:

| Property | Desired configuration |
|---|---|
| CPU quota | Unlimited for physical benchmarking |
| CPU topology | Full i9 topology visible and verified |
| Memory | Explicit, scientifically appropriate limits |
| Corpus access | Read-only native filesystem mounts |
| Build and output | Dedicated writable directories |
| Network | Disabled during measurement |
| Privileges | Rootless, minimal capabilities |
| Credentials | Never exposed to experimental code |
| Performance counters | Explicitly verified where required |

Before adopting it, conduct paired native-versus-container measurements to establish whether the container materially affects our results.

## My recommendation

Make Podman an **execution backend for the existing cooperative queue**, not another scheduler or experimental lifecycle.

Keep `just workstation-queue`, the existing receipts, evidence branches, continuations, budgets and cooperative yielding semantics intact.

The key conceptual point is that **the earlier we permit autonomous experimentation on your physical machine, the more important it becomes to separate experimental execution from authority over the machine itself.**

This is a substantive safety improvement motivated by the new research methodology, rather than another round of speculative swarm infrastructure development.

---

## Owner follow-up (verbatim)

> right, please make a work task that will develop this housing, put your previous response verbatim in the journal then write the work task which is to include mention of lmmx/claude-container which i had written to use claude code locally and which i had a configurable setting that could define how much memory (RAM) to give it. the main benefit here is going to be avoiding unmounted dirs being accessible (and thus subject to accidental harm). we would in this case want to mount the local state dir and the repo, and i dont think much else. oh, the rust toolchain of course. but locked down in the same way that the claude-container program did so for claude code

## Source verification for the commission

The reference implementation is [lmmx/claude-container](https://github.com/lmmx/claude-container), notably its README, `assets/compose.yml`, `assets/compose.locked.yml`, `src/mounts.rs`, `src/compose.rs`, `src/host.rs` and tests. Its documented memory control is `CLAUDE_CONTAINER_MEM` (default 4g; none disables); it drops all capabilities, enables no-new-privileges, and limits PIDs. It probes whether rootless memory limits are supported. The new task must verify the actual effective containment and memory configuration; do not silently treat an unenforceable requested RAM cap as enforced. The Claude-specific proxy and authentication stack are not required for offline experiments.

The owner's main objective is protection of unmounted host directories from accidental access or harm, not creation of another scheduler. Keep the mount surface narrow. The repository and necessary repository-local workstation state are in scope; corpus and toolchain access must be explicit and justified. Trusted scheduling and publication state and credentials must not be writable by arbitrary experimental code.
