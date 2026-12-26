# One team from scan to first epoch

[Forecast and stop conditions](../T-RULE.md), committed at `8ceac7513`.
T builds on the baseline, independently of S. Only [t.patch](t.patch)
and [team.rs](team.rs) change the staged decoder. The fast path and the
fault fixtures use safe Rust. No working-tree decoder or default changes.

## Lifetime and failure argument

1. Keep exactly the scanner's per-stripe input, order and 64 KiB refusal
   points. W−1 background scanners each own a completion sender and one
   assignment receiver. Every sender can publish one vector even when
   the caller has yet to receive anything. Capacity is W−1. After sending,
   drop the sender **before** awaiting an assignment. Otherwise, if one
   report is missing, the caller could wait for a disconnect that a worker
   blocked on that same caller is preventing.
2. Dropping the caller's senders wakes any scanner left waiting, including
   after partial launch, refusal or panic. There is no fixed-size barrier
   to strand survivors. The caller retains stripe zero and moves other
   vectors into their original order before concatenation. Summed block
   limits stay in force. No partial prefix goes to a worker at this point.
3. The caller computes the original levels, shape and first reservation,
   and constructs D decoder scratch areas. Drop incompatible surplus
   senders. Send each remaining thread its own `&mut Decoder` and shared
   references to the pool and immutable inputs. Only `Pool::take` can
   split the borrowed destination, exactly as before. A lost assignment
   cancels the pool. The original per-worker panic catch and all-waiter
   cancellation apply to both types of epoch. The primary runs on the
   caller. All synchronization added here is once at handoff.
4. Output, bits, decoder storage and pool all have owners outside the
   Rust scope. There is no lifetime extension. No assignment receiver
   escapes its thread. The scope joins before the caller inspects state,
   checks validity or rebinds an empty tail. Growth, if needed, can then
   replace the destination and resume the ordinary later epochs. Every
   speculative failure still drops the entire result before fallback.

The first build drafts lacked the explicit `'out: 'team` bound and
tried to reborrow the outer bits for validation. The compiler rejected
both. Final validation uses `decode.bits`, precisely the existing loan.
The staged uninstrumented library and both identity fixtures now pass
`cargo check --release --locked --lib`. Exactness, measured operation
counts and the disassembly filter are pending.

## VM checks

Follow [the S setup](../S-HARNESS.md) first, retaining the unmodified
control builds, raw truth and block and mutation records. Set `P` as
there. The scripts use separate arm names and refuse to replace output.

    d=$P/team
    python3 -B "$d/build.py" "$S" stage
    python3 -B "$d/build.py" "$S" stage --kind team --arms t base
    python3 -B "$d/build.py" "$S" build
    python3 -B "$d/build.py" "$S" build --kind team --arms t base
    for step in dis public lib trace mechanism verify-public; do
        python3 -B "$d/probe.py" "$S" "$step" || break
    done

The `team` builds use [hooks.py](hooks.py) and [trial.rs](trial.rs).
They record actual Rust thread IDs, job identity and delivery length,
successful messages, releases and retirements. They also exercise 18
failure paths, two excess-candidate cases, and then valid data.
Faults 1–5 interrupt the scan or transmission, 6–7 panic with a plan
or finish outstanding, 8–10 fail reservation, unwind setup or refuse
growth. Injecting a spawn refusal tests the exit after that many successful
launches. It does not force OS resource exhaustion. A timeout stops the
check. Panic output is retained independently. Hidden controls exist only
in these fixture binaries. The `bare` tests keep the uninstrumented API
and unchanged public driver. The block comparison consumes previous
control metadata only in Python, after the entire decode has returned.
Neither fixture uses time for the mechanism decision.

The handoff price also includes 1 µs for one small auxiliary vector of
stripe results. The sender vector replaces the previous vector of join
handles. The bounded channel price includes the queue and endpoint
allocations and releases. Any advantage in joining or copying handles
is left uncredited.
