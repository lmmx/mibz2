"""Add a read-only maximal-run birth observer to the pinned research unpacker."""

import sys
from pathlib import Path

source, dest = map(Path, sys.argv[1:])
text = source.read_text()
replacements = (
    ("Column unpack(Reader& in) {",
     "template <typename Observer>\nColumn unpack_observed(Reader& in, const Observer& birth) {"),
    ("if(col.runs.empty()||col.runs.back().symbol!=c)\n"
     "            col.runs.push_back({col.n,0,len,c});",
     "if(col.runs.empty()||col.runs.back().symbol!=c) {\n"
     "            birth(int(col.runs.size()), col.n, counts);\n"
     "            col.runs.push_back({col.n,0,len,c});\n        }"),
    ("// Optional independent byte-level check",
     "Column unpack(Reader& in) {\n"
     "    return unpack_observed(in, [](int, int, const std::array<int,256>&) {});\n"
     "}\n\n// Optional independent byte-level check"),
)
for old, new in replacements:
    assert text.count(old) == 1, old
    text = text.replace(old, new)
dest.write_text(text)
