#!/bin/bash
# targets.sh : assembles lanes.s for Linux, macOS and Windows (clang and LLVM's tools), without running it, and looks at each object: three functions,
# unwind information for each, and no jump of the loops that touches the end of a 32-byte window.
set -e -o pipefail
here=$(cd "$(dirname "$0")" && pwd); d=$(mktemp -d); trap 'rm -r "$d"' EXIT
one() { # OBJ, target, local label, name
  { echo .intel_syntax noprefix; echo ".set OBJ, $1"; cat "$here/src/lanes.s"; echo "LANES $3, $4"; } > "$d/$1.s"
  clang -target "$2" -c "$d/$1.s" -o "$d/$1.o"
  local n u
  n=$(llvm-nm "$d/$1.o" | grep -c " [Tt] $4_")
  if [ "$1" = 3 ]; then u=$(llvm-readobj --unwind "$d/$1.o" | grep -c "StartAddress: $4_"); else u=$(llvm-dwarfdump --eh-frame "$d/$1.o" | grep -c " FDE "); fi
  echo "$2: $n functions, $u with unwind information"
  [ "$n" = 3 ] && [ "$u" = 3 ]
  python3 -I - "$d/$1.o" "$4" <<'P'
import re, subprocess, sys
text = subprocess.run(['llvm-objdump', '-d', '-M', 'intel', '--no-show-raw-insn', sys.argv[1]], capture_output=True, text=True, check=True).stdout
for name in ('one', 'two', 'three'):
    body = re.search(r'<%s_%s>:\n(.*?)(\n\n|\Z)' % (sys.argv[2], name), text, re.S)[1]
    at = [(int(l.split(':')[0], 16), l.split(':', 1)[1].strip()) for l in body.split('\n') if re.match(r'\s*[0-9a-f]+:', l)]
    top = next(a for a, i in at if i.startswith('shrx'))
    end = next(k for k, (a, i) in enumerate(at) if i.startswith('jne') and ('0x%x' % top) in i)
    jumps = [k for k in range(end + 1) if at[k][0] >= top and at[k][1][0] == 'j']
    # a jump fused with the instruction before it: from that one's start to the byte after the jump
    touch = [k for k in jumps if at[k - 1][0] >> 5 != at[k + 1][0] >> 5]
    print(f'  {name}: loop of {at[end + 1][0] - top} bytes, {len(jumps)} jumps, {len(touch)} at the end of a window')
    assert top % 64 == 0 and not touch
P
}
one 1 x86_64-unknown-linux-gnu .L cfe_lane
one 2 x86_64-apple-macosx11 L _cfe_lane
one 3 x86_64-pc-windows-msvc .L cfe_lane
