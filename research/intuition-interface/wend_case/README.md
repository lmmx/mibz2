# Can both spell blue-red?

Open [the comparison](examples/index.html) locally. Start with the controls as shown. Try Thorough, then Independent, then y, then Shared again. Watch which of the ring, dot and recorded verdict changes. Below the comparison, predict what will happen to two identical pictures. The page is self-contained. GitHub displays the HTML source.

Read [the journal from §09](../JOURNAL.md#09--wend-28-december-2026--can-they-do-it-together) for the reasoning. [TRIALS.md](TRIALS.md) records what was already known at the common branch point. [The inspection file](examples/inspection.json) holds both proof traces, the short-alphabet control, example sets, failed edit laws, finite decoders and counterexamples.

## Run the lab

From the mibz2 root, run `cd research/intuition-interface`. Run every command below there. Python 3.11+ and the standard library suffice for the experiments, rendering and ordinary tests. Wend is only needed to refresh the recorded observations.

```sh
python3 -m wend_case.derive_pair --trace
python3 -m wend_case.derive_pair --route substitute
python3 -m wend_case.derive_pair --short
python3 -m wend_case.separate_pair
python3 -m wend_case.edit_pair
python3 -m wend_case.build
sha256sum --check wend_case/artifacts.sha256
python3 -m unittest -v
```

The build writes six files to [examples](examples). Use `--out /tmp/wend-reading` to compare a variant. The [join reading](examples/join.txt) and [substitution reading](examples/substitute.txt) use the same contrast. The [shared plate](examples/shared.svg) and [independent plate](examples/free.svg) give the same outputs two different permission masks. No server or external assets are used. The optional browser test requires Playwright for Python and Chromium.

```sh
python3 -m wend_case.check_page --browser /usr/bin/chromium
```

To supply a personal sentence, create a TOML file with the stanza below, replacing the last line. Use `python3 -m wend_case.build --voice /path/to/note.toml --out /tmp/wend-reading`. The line appears within the expandable argument in the HTML. Only the author can judge the wording. Copy a changed anchor from `bindings` in the inspection file after checking the changed claim. The optional call to the old `compose.annotate` also loads the first study’s fixtures through its imports.

```toml
[[line]]
credit = "author"
after = "reason"
binds = "cross/fresh/shared|cross/fresh/independent|red|blue|False|(1, 0)"
words = "Replace this with your own wording."
```

## Reading the cases

Each slot takes red (index 0) or blue (index 1). Rows choose the left value and columns the right. `fresh` uses two distinct Param objects named x, `reuse` uses one twice and `renamed` uses x and y. Shared bindings equate common names. Independent bindings allow all pairs, including equal values.

| Form | Left | Right, shown with x | Place in the trial |
|---|---|---|---|
| cross | `{x}-red` | `blue-{x}` | original |
| aligned | `{x}-red` | `red-{x}` | original |
| copy | `{x}-red` | `{x}-red` | original |
| mirror | `{x}-blue` | `red-{x}` | added to test the opposite orientation |
| short | `{x}-a` | `b-{x}` | a and b instead, fresh, both settings, outside teaching search |
| repeat | `{x}-{x}` | literal `red-blue` | outside the two-slot model |

A, B and C use [the same small subject](subject.py). A is a separate evaluator for the original Term data. B computes exact minima over disclosed observations by keeping one shortest prefix for each surviving set of policies. C enumerates writes on four source states. The cross-comparison calls [the original factor test](../factor.py) on 26 cases. The common-suffix challenge was added **after** that comparison. It has an unrestricted string parameter and one replayed witness. The 26-case decoder is left in the inspection file.

## Replay Wend itself

Use CPython 3.14 and a separate checkout of [lmmx/wend](https://github.com/lmmx/wend/tree/b3bd497547e6e45abb168e8bdfe89232f958cd32). A fresh checkout can be made as follows. The script checks the revision and clean status under src, imports that checkout and compares both JSON records byte for byte. It requires no installation of Wend in mibz2.

```sh
source_dir=$(mktemp -d)
git clone https://github.com/lmmx/wend.git "$source_dir"
git -C "$source_dir" switch --detach b3bd497547e6e45abb168e8bdfe89232f958cd32
python3.14 -B -m wend_case.record "$source_dir"
```

Use `--write` only to replace the baselines deliberately. [record.py](record.py) calls the public `T`, `Param`, `render` and `relate` operations. It keeps `builtin_values` at its default and replays every returned equality example. [wend.json](wend.json) gives actual left and right renders and the indices of any returned equality witnesses in each mode. [suffix.json](suffix.json) preserves the positive witness and pair of reports before and after appending a common suffix. Scope is lexical equality of these renderings. The script makes no filesystem or workflow safety decision.

## Recover the three trials

All three commits are ancestors of the research checkpoint and children of `db00794696b3082803b07fd34b14740db0475624`. The [incremental bundle](trials.bundle) preserves their names. It needs the earlier mibz2 checkpoint `aa21757996e2a7f79951c101881d61c6124ca220` in the object database. Use a clone with that history to verify it. The [original standalone bundle](../branches.bundle) still holds the first-return trials.

```sh
git bundle verify wend_case/trials.bundle
git fetch --no-tags "$PWD/wend_case/trials.bundle" 'refs/heads/experiment/*:refs/remotes/wend-trials/*'
git branch -r --list 'wend-trials/*'
```

| Ref in the bundle | Commit |
|---|---|
| experiment/wend-derivation | `3c018908f9bdd3f9a1159290ceedee033b9a12fe` |
| experiment/wend-separation | `b909e6b5514e29bfd07353fd11ba542a222dadad` |
| experiment/wend-edits | `7aa9d138c7092c7d5463197a9f2111544ad17076` |

To test just one restored trial without switching branches, use a temporary directory.

```sh
dest=$(mktemp -d)
git archive wend-trials/wend-edits:research/intuition-interface | tar -xf - -C "$dest"
(cd "$dest" && python3 -m unittest discover -s wend_case -t .)
```
