# Where do I resume?

**A lab for expository annotations on mibz2.** Two entries write exactly the same nine bytes, `a banana,`. Each needs a different destination. Even their next nine bytes agree. How would you equip a reader to notice this, work out why it matters, and use the distinction on another block?

Open the [interactive reading](build/index.html) in a browser. Reveal the two destinations, read ahead, then replay the disappearance of a stop. Try the [new block](build/try.txt) before opening the [key](build/key.txt). The [second reading](build/recut/index.html) changes the first example, the order of the questions and the derivation while preserving a writer's sentence. All assets are embedded. No server, generation service or network connection is needed.

The [research journal](JOURNAL.md) records the motivating evidence, competing representations, counterexamples and limits. [Prior art](PRIOR-ART.md) connects the experiments to the program's mathematics, performance interface and earlier work in explanation, teaching and visualisation. The files here are an independent study. The lab runs independently of Cargo and the decoder. Everything needed for the two readings lives in this directory.

## Second study · Wend

[Can both spell blue-red?](wend_case/examples/index.html) takes all three experiments to a question about compatible assignments. Two different settings produce identical pictures until the same edit is applied to both. [Reproduce the trials and recover their branches](wend_case/README.md), or read [the journal from §09](JOURNAL.md#09--wend-28-december-2026--can-they-do-it-together). The original study and its bundle remain below.

## Three experiments on the same mechanism

| Branch | Run | Try to break it |
|---|---|---|
| `experiment/derivation` | `python3 derive.py --trace` | Supply two equal words to a rule that needs consecutive paths. Use `--inverse` to exchange proof producers. |
| `experiment/separation` | `python3 separate.py` | Hide the destination. Can all seven starts together still exclude a reader who always stays put? |
| `experiment/cuts` | `python3 cuts.py` and `python3 plate.py` | Change the lengths of the hops while keeping the circuit fixed. Which row lost an entry? |

The `study` branch puts those independent trials side by side, adds authoring, media comparisons and a new transfer task. Run `python3 factor.py` to test whether one observable result suffices for a later question. For each cell [inspection.json](build/inspection.json) contains either the finite decoder or a pair it cannot distinguish. The [animation](build/replay.svg) uses the same frame function as the [still](build/plate.svg). Contrast the [address view](build/positions.svg). Its six fixed positions stand for rows 0, 1, 2, 12, 13 and 14.

## Build and inspect

From the mibz2 repository root, run `cd research/intuition-interface`. Run all the following commands there. Use Python 3.11 or later. The core experiments and rendering use only the standard library. Both sets of rendered examples are checked in. To view them interactively, open the local HTML files after checkout. GitHub shows their source.

To rebuild both readings and compare every byte to this checkpoint, run

```sh
python3 build.py
python3 build.py --account author/recut.toml --out build/recut
sha256sum --check artifacts.sha256
python3 -m unittest -v
python3 factor.py
```

For the optional Rust comparison, run `python3 verify.py --rust --source ../..` with rustc on PATH. This compiles a small standalone harness in a temporary directory and compares the illustrations, shipped limit and function extract against this mibz2 checkout. The source files are pinned in [anchors.toml](evidence/anchors.toml). The two JSON fixtures and Rust extract come from lmmx/mibz2 under its [MIT licence](evidence/LICENSE-MIT). The selection functions at lines 132–180 also match the release shown in the film. The film uses an illustrative limit of two for these small cases. A real decode at the release setting would not use this map for them.

The optional `python3 check_page.py --browser /usr/bin/chromium` runs the two readings through Playwright after building both. See [checks](CHECKS.md) for what was actually run. Keep the output directories when checking the two readings side by side. For intentional changes, direct the new build to another directory with `--out` to preserve the baseline.

## Change the account

1. Copy [study.toml](author/study.toml). Set `focus` to 13, keep the route forward, and rerun the build into another output directory. Inspect the before and after partitions in `inspection.json`. Then change `first_question` to `"change"` and the route to `"inverse"`. [recut.toml](author/recut.toml) is the completed example.
2. Run `python3 compose.py --account author/recut.toml --bindings`. Each entry anchor specifies the actual start, bytes in hex and landing. The definition anchor names its example, mark, threshold and retained set.
3. Copy [voice.toml](author/voice.toml) and substitute your own line with credit `"author"`. Set its anchor using the bindings. Pass `--voice my-voice.toml` to the build. A remark about a particular hop will need review if that hop changes. The exact brief excerpt in the default file is from the message headed Louis, 053, in the linked drafting record. It is a draft, not an endorsement of this study.
4. Compare [the reading with the writer's line](build/reading.txt) and [the rule output alone](build/checked.txt). A writer may say something the machine cannot check. The rule output never uses that line as evidence.

To change the questions themselves, edit the small Python experiments. The TOML options deliberately cover just this example. The scripts do not infer a writer’s reasons from prose or infer anyone's mental state from a correct answer.

## Restore the experimental histories

The checkpoint imports the study as a subtree. Its first parent is mibz2 at `10320074ab71d075a789168dd266b3ea43e813d7`. Its second parent is the complete original study at `59ca8711470c6ba9e91714bed5196fee06e43bb5`. The original commits have the standalone directory layout. All files added to the mibz2 tree live under `research/intuition-interface/`.

The self-contained [Git bundle](branches.bundle) preserves the original branch names even in an archive or shallow checkout. To inspect the original branches without changing your mibz2 worktree, run the following from this directory, using a new destination outside the repository.

```sh
git bundle verify branches.bundle
git clone branches.bundle ../../../intuition-standalone
git -C ../../../intuition-standalone branch -a
git -C ../../../intuition-standalone switch experiment/cuts
```

| Original ref | Commit |
|---|---|
| `evidence` | `cf765bc22a4d26b710217d9568d53bff314cf1e4` |
| `experiment/derivation` | `52290fc917fb950e647f3353d99d3feb48452b19` |
| `experiment/separation` | `475a998118f096d1afe83aafb80e093e3db72ced` |
| `experiment/cuts` | `f423d32de4d70cd98478b35abe66b72af7373814` |
| `study` | `59ca8711470c6ba9e91714bed5196fee06e43bb5` |

The three experiments branch independently from `evidence`. To regenerate the full comparison in the standalone clone, switch back to `study` and run the two Python build commands in its root. The rendered baselines and [their checksums](artifacts.sha256) belong to the mibz2 checkpoint.
