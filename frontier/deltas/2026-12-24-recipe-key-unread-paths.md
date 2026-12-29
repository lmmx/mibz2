claim: opt-in-heavy-ci
by: claude-code
outcome: partial
evidence: bench/test_ab_validation_keys.py; .github/ci_scope.py --self-test; Actions runs 51551667852 (#3999's recipe validation), 51569715327 (daily, 24 December), 51577541937

**What was asked:** find what opt-in CI still over-classifies, starting from #3999 and #4000, and make the smallest correct change to the key or the classifier (owner, 24 December 2026).

**What I found:**
- **#3999** changed `bench/release-chain.toml` alone. Each recipe's key hashed all of `bench/`, so all 18 live recipes were validated again. The file had no scope either, so the decoder suite, the wheels and the benchmark ran. On master, `bench/` was the only thing that moved in three all-recipe runs since 21 December: two release declarations, and the archiving of 0.5.35's History records.
- **#4000** changed `research/cost-map/results/stage-pages-data.json`, which only the site reads. No key moved. The classifier selected the whole suite because one live validator names `research/cost-map`.
- **That validator, `bench-worker-kernel-stack-i9`'s, copies the whole checkout.** So a bare list of files that nothing reads would have been false.
- **The key also missed real inputs.** The daily run found validators reading `frontier/tools/experiment_lifecycle.py` (through `bench/cooperative.py`) and three research directories outside their keys. A change to any of them reused old passes. Nobody was told: on 22, 23 and 24 December the job that files the issue died on `Argument list too long`, because that one validator had read thousands of files.

**What changed:**
- `bench/ab-validation-inputs.json` lists `unread` paths, which the key leaves out. The list is enforced by the trace that every validation already takes: a run that touches one fails and stores no pass. A git command is judged by its arguments, since strace cannot see objects, and counts as reading everything unless those show otherwise. New and unknown files under `bench/` still move every key.
- `ci_scope.py` reads the same list, and gives the release declaration the scope of the frontier's tooling, whose job already runs its suite. The benchmark workflows ignore it.
- The inputs the daily run named are now hashed, and its issue goes to `gh` by stdin with long lists cut short.
- `bench-worker-kernel-stack-i9`'s row is retired: its bundle was read on 19 December (KEEP, evidence 05a14bed), and a read entry is removed.

| the same diff | recipes validated, before | after | decoder suite, before | after |
|---|---:|---:|---|---|
| #3999, the release declaration | 18 of 18 | 0 of 17 | yes | no |
| 0.5.35's History records | 18 of 18 | 0 of 17 | yes | yes: tests may read them |
| #4000, the Huffman update | 0 of 18 | 0 of 17 | yes | no |
| an unknown file in `bench/` | 18 of 18 | 17 of 17 | yes | yes |
| `experiment_lifecycle.py` | 0 of 18 | 17 of 17 | no | no |

**What review changed** (#4023, review 6496775369, NOT FIT at 280c7a18): the first version exempted `git rev-parse`, `rev-list` and `cat-file -e` whatever they were asked. But an object's name, or whether it exists, tells of the content: `git rev-parse -q --verify HEAD:bench/release-scaling/0.6.0` would have stored a pass that the next commit falsified. No live validator does it. A git command is now judged only when its subcommand and all its options are on a short list, names below a listed directory or relative to another match, and a link to or rename of a directory that holds an unread path counts. A second look (at e76bf791) found that list too short and too loose. It lacked `rev-parse --is-shallow-repository`, which the History recipes' validator runs when a row names its candidate by commit: such a row would have been refused. The rows of today name tags, so no trace showed it; a test now traces that code both ways. `archive --prefix v0.5.36 HEAD` took the option's value for the commit, and an absolute `-C` into a listed directory was not followed. All 18 traces give the same answer as at first.

**Compatibility:** admission runs master's reader on the pin's own inputs file. A pin without the list keeps its key: every manifest on the last 22 master commits (17 pins, 306 recipe keys) is still admitted.

**Caveats:**
- Merging this moves every key once. It should not land while a release's History pins are waiting for their validation.
- A new file in `frontier/tools/` now moves every key, though only two validators list that directory. That happened 5 times in the last 14 days, so it is hashed for all and not declared for each.
- The trace follows programs. One that reads git objects without running `git`, or asks a daemon to, is not seen.
- A validator that starts to read an unread path only in the physical run is not seen, as before: the key covers validation.

**What's next:** the largest remaining cause is the key's Justfile preamble, which hashes every recipe's variables: it alone moved nearly every key in 4 of the last 20 master commits that moved any. #3862 narrows it, but changes the key of existing pins, whose manifests would then be refused. It needs the same per-pin switch. Rows whose bundles have been read also keep their recipes live, and each costs a leg.

**Incidents:** none
