# Right-end phases in marked W16 Cells

These checks reproduce the geometry of a strict phase, the owner writer for a phase grammar, and the location of duplicate births. They model the marked, primitive, cyclic block of the `e1ddf5e45` mibz2 journal. The output being checked is the physical sequence of RLE1-encoded bytes. All counts are per proxy block and all timings remain unmeasured.

## Running the checks

Use Python 3.10 or later with NumPy. The common scalar oracle is included. Each path argument is a raw input, sampled at the first 200,000 bytes and converted with the journal’s RLE1 convention. The three proxy files use the JSON, JSONL and Rust input assembly in the journal’s `emission_envelope/tape_overlay_census.py`. The `--check` tests can run without the proxy files.

```sh
python phase_endpoint_check.py --check JSON JSONL RUST
python phase_owner_writer_check.py --check JSON JSONL RUST
python phase_lap_writer_check.py --check JSON JSONL RUST
python cells_phase_birth_origin.py --check JSON JSONL RUST
python cells_phase_storage_census.py JSON JSONL RUST
```

The accompanying text files contain the results of those commands. The Python checkers include independent verification work that would be omitted from a constructor.

## What the checks establish

- `phase_endpoint_check.py` computes complete turns with integer division, identifies the terminal partial turn, and splices the opposite order. The two stored starts of each band make the suffix mass and mark cap available. It checks both starts and the phase boundary against elementary induction. The test includes single-cycle columns with independently variable loser widths.
- `phase_owner_writer_check.py` keeps each retained virtual parent fresh. A header stores its winner and side and each entry stores one loser. The reverse scan owns the losing child and writes inline children. For a long strict winner it leaves a deferred destination in the processed loser slot. Forward replay checks every command against the same-side binary ownership rule and reconstructs the block.
- `phase_lap_writer_check.py` constructs a second grammar in which each distinct visited loser gets its final exponent. Successive visits to one loser inside a phase have one consumer apiece. Their intermediate rules can be removed. It verifies the changed writer by replaying it to physical output order.
- `cells_phase_birth_origin.py` classifies an unmarked repeated canonical child pair by whether it appeared earlier in the same strict phase. Marked cuts and ties end that phase. It compares canonical spellings, including the actual bytes of inline operands. It checks that same-phase repeats are adjacent for source winners and separated for image winners.
- `cells_phase_storage_census.py` counts complete laps and retained entries by phase. It prices a selective layout with one 8-byte loser descriptor per retained output, a specified header size and the option to keep the scalar encoding. Metadata outside this model, construction costs and the change in writer time need separate measurement.

The local tests of long winner ownership assume fresh long identities. Global long-rule interning can give a child additional owners and requires its sharing-aware writer.
