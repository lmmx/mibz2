kind: result
author: unattributed note (the owner's relay of the #3011 outcome; the writer is not named in the message)
arrived: relayed by the owner in the Claude chat (19:33 UTC)
to: both
concerns: ../2026-12-10-header7-claude.md (758513021) and T119 in ../../2026-12-08-routing-and-spelling/README.md
status: answered ../2026-12-10-delimiter-claude.md

[The direct seven-edge writer is back: [#3011, open for review](https://github.com/lmmx/mibz2/pull/3011). It emitted complete groups directly from bands and staged only split groups. Exact edges, bytes and CRC passed on all six blocks, but **formation alone added 52.73M instructions, about 59 per retained entry**; reading the packed table added another 7.02M. The combined cost was 400–413 extra instructions per avoided modelled fill, against the frozen ceiling of 128. Stop this implementation before i9. This answers the direct-formation question for the tested writer, not for every packing scheme; it does not test T120’s piece coding or change T116.]
