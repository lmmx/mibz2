# Can I throw the address away?

## 28 December 2026 · before the experiments

Here is a question I can get wrong even after I have learnt to recite the definition of a first return. I have written the right nine bytes. May I now look up where to resume by looking up those bytes?

The film suggests a particularly good trap. The opening phrase and its next occurrence agree on the bytes. They land on different rows. Even checking the following space might be useless. How far would I have to read before I could tell?

The task for this study is to make it possible to *derive* an answer, see where that possibility is lost in transmission, and let a writer change the example without surrendering a sentence. The live drafting conversation and its reconstruction are outside this experiment. mibz2 is a read-only subject here. I will keep a separate local repository and preserve independent implementations.

### Criteria set before running the comparisons

Use the film's two small inputs. Check the anchors against the extracted Rust selection functions and the answers against the film's recorded links, a forward walk and a backwards construction. Use a new input set of all binary last columns through length six, every primary, limits 0, 1, 2 and 16. These include columns that need not encode one string. Demand equality only for retained starts, including singleton cycles. No throughput or reader estimates.

* Try to construct a new answer from earlier answers. Reject a splice on the wrong row, a scope change passed off as a fact, and an explanation whose motivation has no warrant. A list of prerequisites alone fails.
* Try to teach by separating competing predictions. Compare what can be distinguished by phrase, length and complete entry. Count an unresolved rival as unresolved even if it seems silly. Give a concrete indistinguishable pair or a minimal distinguishing set for each projection.
* Try to make the stop itself editable. Require that removing it and restoring it preserves every byte in order and returns the original account. Inspect the boundary in a still and in time. Check a change to a different occurrence, a stale author intervention and a second build in a fresh process.
* Keep failures visible. Passing these tests cannot show that anyone understood. Leave an unanswered transfer task and its independent check accessible separately.

The common ground will be the problem, two observations from the film and the ordinary walk. Avoid a common language for explanations until different representations have had a chance to disagree.

## 01 · What would count as an annotation?

I started at 10:59 in the [film script](https://github.com/lmmx/mibz2/blob/10320074ab71d075a789168dd266b3ea43e813d7/research/explainer-film/SCRIPT.md). There is a space after the comma. The viewer is asked which hop writes it. There is a pause. For once a change of understanding has a visible consequence. Whoever answers has committed to a boundary convention. If we put the space on the wrong side, we can still write the same text.

A source range can tell me where the loop lives. A trace can tell me that the row changed. Neither tells me why this particular pause belongs *here*. The previous scene made it possible to specify a set of stops. The question makes you use that set. The next scene can now ask whether two movements may be replaced by one. I would like to be able to annotate a mechanism with this succession of obligations, including the reason one answer entitles me to use another.

I used the [drafting record](https://github.com/lmmx/mibz2/blob/cd9d5c51fcde14a1a34f096ae3f1b96729369d67/research/explainer-film/SOCIAL-DRAFTING.md) as observations about what went missing. I did not reconstruct the conversation procedure. These are design inferences from particular passages, with the published [thread](https://github.com/lmmx/mibz2/blob/10320074ab71d075a789168dd266b3ea43e813d7/research/explainer-film/SOCIAL.md) as a separate object.

| Evidence | Consequence tried here |
|---|---|
| 005 asks what was kept. At 9:09.50 the film ties a retained row to having an entry. At 9:16.97 two rows starting with a space get different treatment. | Make membership a computed input. Show that equal first letters do not decide it. In the miniature, L[5] belongs to a run of three a’s, L[2] to two commas. |
| 031 asks for a standalone caption. 033 distinguishes equal characters from the rows they come from. | Run the example without the film. Use *two* occurrences with matching words. |
| 041 and 081 resist adopting the picture's vocabulary as the program's. | Erase every mark and ask which facts can still be stated in row and byte coordinates. Treat a colour as a local encoding with a key. |
| 053 offers a concise definition. 055 reports that “first” and “return” remain obscure. 057 objects to losing the writer’s material in a repair. | Keep the exact draft line and let a positive return, a single space and a singleton orbit do separate jobs. The line is neither a verified premise nor a template to rewrite. |
| 059 wants a reason for packing. 061 and 069–071 worry about unsupported names. | Separate a goal, an operational consequence and a historical attribution. No licence to infer a cache benefit from a smaller map, or an explanation from the name of a method. |
| 075 and 077 ask what is visible when the blocks stack. At 13:37–14:05 the cut checks the word and the destination, and limits the scope of the proof. | State which equality each mark is supposed to preserve. Deliberately try to break one. |

The film’s [Return scene](https://github.com/lmmx/mibz2/blob/10320074ab71d075a789168dd266b3ea43e813d7/research/explainer-film/src/scenes/first_return.rs) already has an interesting interface. It searches the recorded walk for the next stop, reveals tiles and an arc, even fades out the text the decoder does not possess. Its local clock and the edited narration clock differ. I read the executable scene, cut script, evidence ledger and fixtures, without judging the recorded voice or the final video playback. My experiment asks if one can retain the *reason* for the arc and the pause when the scene has gone.

## 02 · Establish a small territory

The common subject is an arrow of the induced walk. In the teaching model let L be the last column, F its stable sort and Ψ the stable sorting permutation, so F[x] = L[Ψ(x)]. A step emits F[x] and moves to Ψ(x). Give the primary row and every row belonging to a maximal L-run of width at most ℓ an entry. Call the set K. When a long run contains the primary, its two fragments keep the parent classification. A cut is not a fresh run analysis.

For x in K let r be the least **positive** k with Ψᵏ(x) in K. Write

    E_K(x) = (F[x] … F[Ψ^(r−1)(x)], Ψ^r(x)).

The landing starts the next word. This convention makes it possible to paste two answers without a missing or duplicated byte. Coordinates are original row numbers. A film link stores a rank and a band number. An actual kernel can use word codes and other link encodings. The teaching pair specifies two results demanded of a hop, without prescribing a storage layout.

| start | departure bytes, in order | resume | rank of resume in K |
|---:|---|---:|---:|
| 14 | `a banana,` | 2 | 2 |
| 2 | one space | 13 | 4 |
| 13 | `a banana,` | 1 | 1 |
| 1 | one space | 12 | 3 |
| 12 | `a banana!!!!` | 0 | 0 |
| 0 | the count byte 0x02 | 14 | 5 |

The last byte belongs to the block **before** RLE1 expansion. The six exclamation marks in the final text are a different observation. The periodic block has 18 rows, three cycles and K = {11}. Its marked circuit is 11 → 8 → 17 → 5 → 14 → 2 → 11. The return word is `banana`, consumed three times to cover the block. A return to the set can be to the same row. Looking for a *different* retained row would fail.

**A direction check matters here.** In [FirstReturn.lean](https://github.com/lmmx/mibz2/blob/10320074ab71d075a789168dd266b3ea43e813d7/research/lean-bwt/LeanBwt/FirstReturn.lean#L116-L129) the LF convention reverses the collected labels. In [checks.rs](https://github.com/lmmx/mibz2/blob/10320074ab71d075a789168dd266b3ea43e813d7/src/open/checks.rs#L48-L84) the independent audit starts at the destination, follows LF until a retained predecessor and reverses its word. The resulting forward entry is indexed by that predecessor. Simply labelling the film's forward arrows LF would exchange the questions “where do I go?” and “who sent me here?”.

**Scope.** I extracted the exact [selection functions](https://github.com/lmmx/mibz2/blob/10320074ab71d075a789168dd266b3ea43e813d7/src/open.rs#L132-L180), compiled them with a tiny driver and compared membership to the model. This exercises the classification rule on singleton records. No claim that this is the fast path. At ℓ = 2 the two illustrations keep 6 and 1 rows. At the [shipped ℓ = 16](https://github.com/lmmx/mibz2/blob/10320074ab71d075a789168dd266b3ea43e813d7/src/open.rs#L2337) the counts become 33 and 18. The [film ledger](https://github.com/lmmx/mibz2/blob/10320074ab71d075a789168dd266b3ea43e813d7/research/explainer-film/EVIDENCE.md) separately explains admission and why neither tiny block gets the pictured map in the release. Neither the threshold nor the performance regime is portable from the illustration.

Checked 2,568 small triples plus the two fixtures at two settings. Rust selection agreed throughout. A stable argsort forward walk and a separate counting LF walk agreed on all 8,186 retained arrows. At the illustrated limits I also read back the film links and band words, checked the ordinary walk against the block bytes, and decompressed each stream with Python bz2. These are different comparisons. I did not run the entire decoder, reconstruct each stream from its bit fields or recheck Lean. [step_represents](https://github.com/lmmx/mibz2/blob/10320074ab71d075a789168dd266b3ea43e813d7/research/lean-bwt/LeanBwt/Elimination.lean#L933-L937) is a model theorem about elimination. My little cut edit is a semantic operation on already specified rows. It does not reproduce the kernel's join schedule.

## 03 · A derivation with a question at its head

[Run A](derive.py) with `python3 derive.py --trace`. The objects are terms in a context of previous results. A rule can demand several different kinds of evidence. Its interpretation constructs a witness and a small piece of language. It may fail. The binder names can be changed freely. The discharged conditions carry the connective force.

1. Suppose we want to skip lookups while preserving both output and resumption. This is our question. No intent has been attributed to the author of the kernel.
2. Select K. A proposed stop can now be tested. From 14 one actually visits 5, 26, 23, 32, 20, 29, 17 and 11 before 2. Every interior row lies outside K. Just reaching 2 would be insufficient evidence for *first*.
3. E_K(14) and E_K(13) have equal words and unequal destinations. Suppose a function of the word alone gives the destination. Applying it to this one word requires two answers. This refutes an entire design choice. It leaves open implicit encodings, computing addresses from other information, and sharing the word.
4. E_K(14) and E_K(2) allow a different move. If E_K(x) = (u,y), E_K(y) = (v,z) and y differs from x and z, then E_{K−{y}}(x) = (uv,z). The two interiors avoid K. Their only new interior stop is exactly the deleted y. This supplies minimality and byte order. In the example, the space joins the preceding word. A *new* stop set was essential.
5. The conditional saving of eight logical entry reads follows from substituting a precomputed hop for nine ordinary steps. No CPU model was supplied. Time, admission, construction and authorial intention do not follow.

An illuminating rejection was asking to splice the two equal words. They look made for each other. But 2 ≠ 13. Equality that licenses sharing is the wrong relation for sequencing. An ordinary prerequisite list would accept the same two upstream items for both arguments.

The inverse producer gives the same inputs to the last three inferences. In the second reading the intervention can come first, once two adjacent answers are available. This is a modularity test. It does not prove the viewer has remembered a premise. The rule claiming that a selected set helps with a goal is an author’s proposed strategy. Its downstream arithmetic is checkable. Its usefulness to a reader remains a hypothesis.

## 04 · Intersections instead of a proof order

[Run B](separate.py) with `python3 separate.py`. Throw away the discourse plan. A proposed explanation of “first return” predicts an answer for each start. A display reveals only a function of that answer. Retain all proposals consistent with what was shown. Composition is intersection, so order and repetition have no effect on the final state. That is both the attraction and the obvious psychological defect of this experiment.

There are eight explicit rivals to the rule. Test at time zero, take one ordinary step, go all the way round, wait for a *different* retained row, include the landing byte, merge away one-byte words, reverse the word, or write it and stay put. The ninth rival is a family. Give it the correct bytes and let **any** function of (table, word) choose a retained destination. A set of possible destinations for each key suffices. An observation intersects that set. An empty intersection is the certificate of impossibility. A single example can never reject this family.

The search tries subsets of the seven retained starts by increasing cardinality. Continuations are ordinary bytes observed *after* the proposed landing. This assumes access to the ordinary walk as a probe, rather than trusting an erroneous predictor to supply subsequent bytes.

| Revealed for each demonstrated hop | What survives after all seven, or smallest successful set |
|---|---|
| length | reversal, staying put, address from word |
| word | staying put, address from word |
| word and next 8 bytes | address from word |
| word and next 9 or 10 bytes | exactly the triple below is shortest |
| word and landing | exactly the same triple is shortest |

First show 1 → 12, writing a space. Reversal, one ordinary step, waiting for a different retained row and address from word still work. Show 2 → 13, also a space. The second space eliminates *only* address from word. Show the periodic return 11 → 11 spelling `banana`. It takes six steps, is asymmetric under reversal and returns to the sole retained row. The three remaining proposals all fail. In the other direction, deleting either space loses the contradiction. Deleting the periodic case loses the test of “different”. The search checks the other triples as well.

Here the banana phrase that started the study loses to a pair of spaces. There is no paradox. The objective was to eliminate a particular set of alternatives with as few starts as possible. A reader may need the long phrase first to understand why the shortcut was worth considering at all. Repeating it may help despite removing no additional rivals. The finite state has no representation of either effect.

## 05 · Move a boundary

[Run C](cuts.py) with `python3 cuts.py`, then `python3 plate.py`. Start from a circuit with a chosen origin. Chop it into nonempty pieces. The list of piece lengths is a view. Editing that list, subject to positivity and conservation of total length, gives a new set of stops by taking prefix sums along the circuit. The original table supplies the missing identities. Editing the byte string itself is deliberately undefined.

    put(c, lengths(c)) = c
    lengths(put(c, w)) = w
    put(put(c, w), v) = put(c, v)

The laws follow because prefix sums and successive differences are inverse on ordered cuts with a fixed origin. Updates to distinct internal cuts commute. Two whole replacements need not commute. That is already a different composition law from B. A one-circuit view of the periodic example has length 6, so asking it to partition 18 steps is rejected. Treating the displayed text length as the circuit length would make the edit ambiguous.

The list [9, 1, 9, 1, 12, 1] becomes [10, 9, 1, 12, 1]. The lost stop is **row 2**, the tenth departure, while the start remains **row 14**. Restore the original lengths and the exact circuit returns. The rule is strong enough to admit the inverse edit, splitting a hop by adding a stop. The semantics keeps every visit. The drawing drops the ring at one visit. A viewer might otherwise infer that a row had been removed from the original input.

### A failed projection and its repair

The top track groups tiles by the original cuts. On the bottom the red ring disappears before the last tile is disclosed. The gap invites a prediction. There are 14 states, timed in fifths of a second. The film of this edit is the function of state and time in [plate.py](plate.py). It can be sampled at a chosen state, played as SVG or inspected by hand. The coloured shapes have a one-to-one key on these seven byte values. Horizontal position is visit order. It is **not** memory location, sorted row number, CPU time or a hidden copy of the text known to the decoder.

I changed the first occurrence to the second. **All 14 visible drawings were identical.** The SVG files differed. Stripping inspection attributes revealed that the remaining drawing instructions were byte-for-byte equal after XML serialisation. A check reading just the attributes could have passed a view from which the requested answer could never be recovered.

[positions.py](positions.py) tries a different visual sentence. Read each strip from left to right. The large ring in a row of six dots marks the start, the nine symbols are its word, the ring on the right gives the destination. The six places mean 0, 1, 2, 12, 13 and 14. With this key, a second procedure using only circle size and position reads off (14, 2) and (13, 1) after metadata removal. The difference is visible without a key. Naming the rows requires one. The plate now loses the history of the edit. Even this readback checks vector structure, not the visibility of small marks to an actual person.

The silent view and the prose therefore have different jobs. One could send the same discrete events to a tactile strip with movable dividers or to an animation system with an authored camera and holds. A new medium would have to declare what survives, supply its own key, and pass an observation test for the next question. Reusing identifiers backstage alone buys very little.

## 06 · Can this result actually feed the next question?

The earlier experiments suggested a test independent of prose. Take a scoped set X of situations, the observation p a unit leaves behind, and the answer q the next unit needs. A receiver given **only p** can determine q precisely when there is a function d on the observed image with q = d ∘ p. Equivalently every pair identified by p is also identified by q. Necessity follows by substitution. For sufficiency choose any representative of each nonempty fibre. Pairwise agreement makes that choice irrelevant.

[The executable test](factor.py) either builds d or returns two situations with the same observation and conflicting answers. This is a particularly small, useful meaning of *enables*. Carry independent results by pairing their observations. Compose decoders when the next domain and scope agree. If a premise is omitted, ask for a separating pair. If the same premise is already available to the audience, project it out of the presentation while retaining it among the receiver's declared inputs.

I gave this receiver the six possible retained starts in the miniature. It does **not** see which start was used. It may use a lookup table calibrated on those six. “Merged” means delete just the landing stop of the first hop, then repeat the question from the same start. A cell marked ≠ names two starts that obstruct factorisation.

| Available | spell | next byte | resume | merged word | merged landing |
|---|---|---|---|---|---|
| length | ≠ 0/1 | yes | ≠ 0/1 | ≠ 0/1 | ≠ 0/1 |
| word | yes | yes | ≠ 1/2 | ≠ 1/2 | ≠ 1/2 |
| word+9 | yes | yes | ≠ 13/14 | yes | ≠ 13/14 |
| word+10 | yes | yes | yes | yes | yes |
| landing | yes | yes | yes | yes | yes |
| entry | yes | yes | yes | yes | yes |

Three surprises are worth keeping.

* Seeing the word and nine further bytes settles the merged word everywhere in this table, yet fails to settle the landing. The two long phrases share the subsequent bytes ` a banana`. From row 2 the tenth byte is a comma, from row 1 it is an exclamation mark. There is no conflict with B’s three-example result at nine bytes. B can refute a word-only strategy using *the spaces*. Here we must decode each individual answer.
* Length alone supplies the next byte on all six starts. When the length is 1 the next byte is always “a”. That spurious lesson fails on the first separating primitive binary block found by a new search, `aab`. Its L is `baa`, all rows are retained, and starts 0 and 1 both write “a”. The next bytes are “a” and “b”. A perfect lookup on an example can be a terrible explanation.
* The landing alone suffices for every column of the matrix. A first-return permutation on K is invertible. If the entire original map is available, inverting the destination identifies the start and hence the word. This says nothing about the cost of inversion, or what a reader remembers. Change the table and the numeric destination alone no longer suffices. A and B therefore need explicit **resources** as well as scope.

This suggests three increasingly demanding checks for a proposed connection. Can the answer be recovered at all? Can it be recovered by the operations actually introduced, within the attention or work budget being assumed? Can a person use it on a fresh example and explain why? The finite test settles the first. A offers particular constructions for the second without a human cost model. The third remains open.

## 07 · Authorship and motivated language

I made the smallest meaningful recut I could think of. Keep the initial question and the exact line from message 053. Exchange the two occurrences, use LF to justify the repeated words, and move the deletion before the collision. Without editing the voice file, the relevant counterfactual now removes row 1 and lands at 12. The symbols are unchanged. The position plate reverses its two rows. Both versions are under the same human wording. The [source](author/voice.toml) includes an example of a more local remark with a stricter binding.

A line belongs to its writer. The anchor belongs to a particular judgement, including its denotation. Author text is passed through literally, escaped in HTML and separated from the checked reading. An archival line must match the excerpt. An original line can be changed freely. If the judgement’s binding changes, rendering that line fails with a request to review it. The system does not decide what the writer ought to have meant. No automatic paraphrase, interpolation or borrowing from another speaker. The experiment preserves a supplied sentence. It cannot guarantee that its new surroundings preserve the writer’s intent.

| What a renderer might want to say | Required evidence here | Limit |
|---|---|---|
| “The entry lands at 2.” | positive first arrival under K, bytes in departure order | this table and scope |
| “The word alone cannot choose a destination.” | equal words and incompatible landings | refuses to infer a particular physical encoding |
| “Removing this stop includes the space.” | adjacent actual entries and a replay with only K changed | an intervention on the abstract model |
| “To resume correctly we need some way to distinguish these cases.” | a stated objective and the conflict | a conditional design reason, no claim about the developer’s mind |
| “This is faster because it fits in cache.” | no such constructor | would need a performance model and discriminating measurements under named conditions |
| “I think of this as …” | an actual writer’s attributed line | can contain a mistake, never a premise |

The guard is a closed set of constructors and a narrow configuration surface. It does not search English for illicit words. A supplied `because` field, invented purpose, unsupported rule, altered archival line and stale local attachment all fail. A freely authored false assertion passes through as **unverified voice**, including the very same causal assertion that is prohibited in computed output. That is intentional. Publishing the combined reading as wholly checked would break the contract. Template authors and the hand-written HTML framing remain trusted. Program changes can of course break the grammar.

## 08 · What survives comparison?

| Candidate unit | Composition | What can be checked | What goes missing |
|---|---|---|---|
| A judgement with a witness | substitution into a rule with multiple premises | kind, order, incidence, scope of conclusion, some derivations | how the reader finds the inference, alternatives outside the rules |
| B demonstration | intersection of possible predictions | ambiguity, smallest separating subsets, informational redundancy | motivation, forgetting, order effects, unknown rivals |
| C edit | split and concatenate a word-labelled path, put back a partition | reversibility, byte order, conserved visits, identity through time | why choose this cut, transfer off the circuit |
| A finite observation probe across the three | factor one answer through another | explicit decoder or a separating pair | cognitive accessibility and cost, generalisation beyond the domain |

A graph can display A’s dependencies but an ordinary edge cannot tell which two results are jointly required or why. A typed calculus can prevent mixing a counterfactual with an actual observation, yet a perfectly typed reference to an unintroduced idea can still bewilder. A visual score can exhibit why a change is local better than a derivation and still discard the answer needed next. I would preserve the disagreements. An initial research interface could ask each proposal for its premises, witness, scope, withheld alternative, and a new question it enables. Each projection would have to exhibit an answer or disclose the loss. This is an experiment to run before standardising a representation.

### A next test that could go against the idea

The [fresh problem](build/try.txt) uses sorted rotations of `abracadabra`. It was outside the teaching-set search. It is fresh for a reader, chosen by the experimenter, and no evidence of transfer by itself. Compare the same worked question with only word tiles, with place marks, and with the ordinary paths added. Before showing the key, invite the reader to predict **both** landings, change one stop, and say in their own words why just one answer changes. Preserve the explanation, including hesitations, separately from the numeric score. Ask for the same distinction again on a second unfamiliar block after a delay. Counterbalance order or use independent groups. An earlier view may teach the answer to a later one.

If readers with only the grouping view can reliably recover the row distinction, look for an undeclared key or side channel. If readers with the position view can read the two rows but cannot transfer, the visible distinction was insufficient. If readers use a different valid account, add that account to B before a *new* comparison. No participants were tested here. I would try another mechanism with different observational losses before trying to specify a common language. I left Wend out to keep these comparisons on one real mechanism.
