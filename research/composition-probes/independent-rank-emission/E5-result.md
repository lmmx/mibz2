# E5 decision • stop after disjoint emission

The oracle yielded 3.1999 codes per group on wiki and 3.0185 on h06.
The actual mask ran, but the [hot code](evidence/E5-hot.txt) issues four
byte stores and the mask, tzcnt, shift and pointer advance sit between
successive reads. This is diagnostic evidence of costs, not an
attribution of the full loss. All lengths, bytes and CRCs agreed on
63,517 wiki and 61,233 h06 pages per pass in both layouts.
[Alternating pairs](evidence/E5-score.txt) give 1.284 [1.181,1.323] D,
1.272 [1.120,1.388] J on wiki. h06 is 1.457 D and 1.397 J.
Even the disjoint test loses. No dispatch, tail overlap or API trial.
Simply increasing the group would increase unconditional work.
A successor must avoid producing the intermediate bytes in the first
place. Move upstream to the word copies in rank induction.
