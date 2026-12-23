#!/usr/bin/env bash
# audit.sh BIN OUT: spill audit of every distinct arm body in BIN (static instructions, frame
# bytes, rsp references, calls) and each body's disassembly into OUT/asm-<arm>.s
set -euo pipefail
bin=$1; out=$2; mkdir -p "$out"
syms=$(nm -C "$bin")
dis=$(objdump -d --no-show-raw-insn -M intel -C "$bin")
printf 'arm\tsymbol\tinsns\tframe\trsp_refs\tcalls\tvpshufb\tindexed_vpshufb\n'
for pair in "A:front_screen::a::front_avx2_u8" "V0:front_screen::variants::v::front::<0>" \
  "V1:front_screen::variants::v::front::<1>" "V1f:front_screen::variants::v::front::<512>" \
  "V5:front_screen::variants::v5::front" "V5w:front_screen::variants::v5w::front" "V2:front_screen::variants::v::front::<2>" \
  "V3:front_screen::variants::v::front::<4>" "V3b:front_screen::variants::v::front::<8>" \
  "V4:front_screen::variants::v::front::<16>" "V12:front_screen::variants::v::front::<3>" \
  "V13:front_screen::variants::v::front::<5>" "V123:front_screen::variants::v::front::<7>" \
  "V1234:front_screen::variants::v::front::<23>"; do
  arm=${pair%%:*}; sym=${pair#*:}
  if ! grep -qF " $sym" <<<"$syms"; then
    printf '%s\t%s\tmerged (identical body to another arm)\n' "$arm" "$sym"; continue
  fi
  awk -v s="<$sym>:" 'index($0,s){p=1} p&&/^$/{exit} p' <<<"$dis" \
    | sed -E 's/^ *[0-9a-f]+:\t//' > "$out/asm-$arm.s"
  f="$out/asm-$arm.s"
  insns=$(grep -cvE '^[0-9a-f]+ <|^\s*$|^nop|data16|cs nop' "$f" || true)
  frame=$(grep -oE 'sub +rsp,0x[0-9a-f]+' "$f" | head -1 | grep -oE '0x[0-9a-f]+' || echo 0)
  printf '%s\t%s\t%s\t%d\t%s\t%s\t%s\t%s\n' "$arm" "$sym" "$insns" "$((frame))" \
    "$(grep -c 'rsp' "$f")" "$(grep -c 'call' "$f")" "$(grep -c 'vpshufb' "$f")" \
    "$(grep -cE 'vpshufb.*\[[a-z0-9]+\+[a-z][a-z0-9]*(\*[0-9])?([+-]0x[0-9a-f]+)?\]' "$f")"
done
