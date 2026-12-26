# Function matching before collecting per-block results

26 December. First use of the paired `*handoff_wire*` switches at
`d864e997e` yielded one terminal part on the H profiles. No individual
result. Keep those aggregates for a check against the original. This
is a profiler setup issue, separate from the reviewed hardware screen.

The Valgrind 3.24.0 source in `callgrind/clo.c` builds a prefix tree in
`get_fnc2`. The first **trailing** star after a new literal is inserted
through the wildcard path. When the literal already exists and the
pattern continues with a star, the later branch starts `offset = 1`
and inserts a literal child into `sub_node`. That child does not
match the empty suffix of the name ending with `::handoff_wire`.
See `update_fn_config2` and `function_left` in `callstack.c`.

Test the diagnosis first with three black-boxed calls to a separate
Rust function ending in the same name. Predict zero intermediate
parts with the two identical wildcard strings and three with only
the dump switch changed to `--dump-after=*::handoff_wire`. The new
literal begins with a colon, so its subtree can be matched separately.
Require the same aggregate events in both toy runs and no residual
events after the new third part. Reject the diagnosis if the toy
does not behave this way.

If confirmed, use that spelling for the actual dump switch. Keep the
collection switch, inputs, traversal, all decisions and the requirement
for exact reconciliation in [the original rule](INDIVIDUAL-RULE.md).
Retain the results of the first invocation as a check of the collection
boundary. No change to either decoder binary.
