# Where do I resume?

**A lab for expository annotations on mibz2.** Two entries write exactly the same nine bytes, `a banana,`. Each needs a different destination. Even their next nine bytes agree. How would you equip a reader to notice this, work out why it matters, and use the distinction on another block?

Open the [interactive reading](build/index.html) in a browser. Reveal the two destinations, read ahead, then replay the disappearance of a stop. Try the [new block](build/try.txt) before opening the [key](build/key.txt). The [second reading](build/recut/index.html) changes the first example, the order of the questions and the derivation while preserving a writer's sentence. All assets are embedded. No server, generation service or network connection is needed.

The [research journal](JOURNAL.md) records the motivating evidence, competing representations, counterexamples and limits. [Prior art](PRIOR-ART.md) connects the experiments to the program's mathematics, performance interface and earlier work in explanation, teaching and visualisation. The files here are an independent study. Neither mibz2 checkout is a build dependency.

## Three experiments on the same mechanism

| Branch | Run | Try to break it |
|---|---|---|
| `experiment/derivation` | `python3 derive.py --trace` | Supply two equal words to a rule that needs consecutive paths. Use `--inverse` to exchange proof producers. |
| `experiment/separation` | `python3 separate.py` | Hide the destination. Can all seven starts together still exclude a reader who always stays put? |
| `experiment/cuts` | `python3 cuts.py` and `python3 plate.py` | Change the lengths of the hops while keeping the circuit fixed. Which row lost an entry? |

The `study` branch puts those independent trials side by side, adds authoring, media comparisons and a new transfer task. Run `python3 factor.py` to test whether one observable result suffices for a later question. For each cell [inspection.json](build/inspection.json) contains either the finite decoder or a pair it cannot distinguish. The [animation](build/replay.svg) uses the same frame function as the [still](build/plate.svg). Contrast the [address view](build/positions.svg). Its six fixed positions stand for rows 0, 1, 2, 12, 13 and 14.

## Build and inspect

Use Python 3.11 or later. Only the optional display test needs third-party software.

```sh
python3 build.py
python3 build.py --account author/recut.toml --out build/recut
python3 -m unittest -v
python3 factor.py
python3 verify.py --rust
```

The final command needs rustc. Add `--source /path/to/mibz2` to compare the illustrations, shipped limit and exact function extract with a source checkout. The source files are pinned in [anchors.toml](evidence/anchors.toml). The two JSON fixtures and Rust extract come from lmmx/mibz2 under its [MIT licence](evidence/LICENSE-MIT). The selection functions at lines 132–180 also match the release shown in the film. The film uses an illustrative limit of two for these small cases. A real decode at the release setting would not use this map for them.

The optional `python3 check_page.py --browser /usr/bin/chromium` runs the two readings through Playwright after building both. See [checks](CHECKS.md) for what was actually run. The ZIP includes the rendered files. A fresh clone of the experiment history regenerates them with the first two commands.

## Change the account

1. Copy [study.toml](author/study.toml). Set `focus` to 13, keep the route forward, and rerun the build into another output directory. Inspect the before and after partitions in `inspection.json`. Then change `first_question` to `"change"` and the route to `"inverse"`. [recut.toml](author/recut.toml) is the completed example.
2. Run `python3 compose.py --account author/recut.toml --bindings`. Each entry anchor specifies the actual start, bytes in hex and landing. The definition anchor names its example, mark, threshold and retained set.
3. Copy [voice.toml](author/voice.toml) and substitute your own line with credit `"author"`. Set its anchor using the bindings. Pass `--voice my-voice.toml` to the build. A remark about a particular hop will need review if that hop changes. The exact brief excerpt in the default file is from the message headed Louis, 053, in the linked drafting record. It is a draft, not an endorsement of this study.
4. Compare [the reading with the writer's line](build/reading.txt) and [the rule output alone](build/checked.txt). A writer may say something the machine cannot check. The rule output never uses that line as evidence.

To change the questions themselves, edit the small Python experiments. The TOML options deliberately cover just this example. The scripts do not infer a writer’s reasons from prose or infer anyone's mental state from a correct answer.

## Preserve the alternatives

The ZIP carries `branches.bundle`. From the unpacked directory, `git clone branches.bundle lab` restores the history. Run `git -C lab branch -a` to see the alternatives. Check out a trial with, for example, `git -C lab switch experiment/cuts`. Each trial branches independently from `evidence`. The comparison lives only in this local research repository. No production integration, remote branches or PRs were created.
