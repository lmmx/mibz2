# Direct admission with only the target and quota

[Prior and decision](../D-RULE.md) at `b503336d8`. The entire proposed
decoder change is [d.patch](d.patch), staged from `935239c7f9ea`. The
working decoder stays untouched. No changes to unsafe code.

The original public predicate and a new private admission function
share the exact machine-dependent condition in `whole_output_at`.
The only caller changed is `decode_parallel_direct`. In particular the
non-fused reader continues through its original full `Machine::here`.
The direct path first rules out a forced plan, a request below the
current threshold or missing kernels. It honors a complete override.
Otherwise it calls the same `MachineCache::target` and `cpu_quota` on
*every* eligible entry. Missing or unreadable facts retain the same
meaning. No independent count of physical cores is substituted for
the checked topology.

The `ab` child in `examples/ab.rs` opens the input, records the read
mark, calls `decode_parallel` and sets the API mark. There is no
`Machine::here` ahead of the call in that child. An earlier `ab`
process or a group of warmups in other children cannot prewarm the
process-local locks. Repeated calls in one decoder process need the
warm price. On refusal, or with readers following the call, later
discovery may pay the two deferred machine-wide reads (the global
L3 query and full topology, together 83 file reads in this fixture).
As in control, static topology is assumed stable over the process
lifetime. This changes the sampling instant for previously unread
machine-wide facts, including a possible transient failure.

## Checks

* [snapshot.rs](snapshot.rs) is inserted inside the existing Linux
  x86-64 test module of the private tree only. Compare to a literal
  copy of the previous decision, using separate real `MachineCache`
  values on recorded fake files. Compare the exact sequence of file
  and directory visits to an independent target plus quota read, vary
  all eligible kernel flags, restrictions and overrides, and require
  equality of the subsequent full snapshots. The unit price cell
  measures one cold and one warm choice on the same cache. The
  follow-on experiment starts over, charging one full snapshot.
* `bare` uses the normal public matrix and controls from S. `fs` injects
  [file answers and counts](fs.rs) in place of host file reads. It
  keeps all cache, hierarchy and topology logic. The [driver](check.rs)
  uses the control's [trial hooks](../team/hooks.py), no `with_machine`.
  It compares every plan and finish to original records after return,
  every byte to the raw references and every mutation result to the
  public control. On ×4 the fresh 10 and warm 20 requests come before
  the 1 and 8 public fallback calls. Their total reads include further
  discovery on fallback. Each other valid input starts fresh at 10.
  The mutation stream is a separate process. The file counts of those
  fallback and mutation calls are diagnostics, without any savings
  credited to the direct timing forecast.
* The duplicate builds are only for correctness and work counts. All
  times from compilation and the test runner are irrelevant.

After the [S setup](../S-HARNESS.md), with its control records intact,
use empty D destinations and run

    d=$P/admission
    python3 -B "$d/build.py" "$S" stage
    python3 -B "$d/build.py" "$S" stage --kind fs --arms base d
    python3 -B "$d/build.py" "$S" check
    python3 -B "$d/build.py" "$S" build
    python3 -B "$d/build.py" "$S" build --kind fs --arms base d
    for phase in features dis public lib fs fs-check public-check; do
        python3 -B "$d/run.py" "$S" "$phase" || break
    done

Both the uninstrumented and filesystem trial trees were reproduced
from the patch and compared file by file. The [local decision](../D-CHECKS.md)
includes the public and library results from both layouts. See the
[call sequences](../D-ORDER.md) before attributing any saving to a
process that later needs full discovery.
