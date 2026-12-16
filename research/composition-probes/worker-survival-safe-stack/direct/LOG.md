# Worker continuation log

* The [scope](PROTOCOL.md) was frozen at cbe52bfb5. The original H file in
  0afb91df carried three unsafe BMI2 wrappers and unsafe calls despite
  the safe-core description. Keep all old evidence at that exact pin.
  Remove these local target-feature annotations and calls from the current
  research tree. The three bodies use ordinary safe slice operations and
  now forbid unsafe. H at this revision has no claim on the old codegen
  results. This change does not touch the library. Original H+I+S did
  not satisfy Rule 1 even before the missing JCC cell, e.g. text x8 CPU
  1.047 > 1.03. No workstation comparison is earned by standalone W.
* Geometry on the first four windows (raw rows in [geometry.tsv](raw/geometry.tsv)).
  The direct path selected ten workers under the test topology and matched
  libbzip2 byte for byte. 82 Open blocks, 73,799,270 bytes, 8,775,312 visits,
  1,648,677 wide visits of which 224,672 exceed 64 bytes. Stock compact
  payload 4,805,175 logical bytes. Eight-byte units, two length bytes per
  record and one 64-byte tail per block place **82/82**, 4,915,808 bytes
  (1.0230), peak 73,912 bytes. Four-byte and two-byte units place 81 and
  70 respectively. Select eight. This is a geometry observation. It omits
  allocated slack, lookup cost, delay and CPU. No speedup is inferred.
