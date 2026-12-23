#!/bin/sh
# Static spill audit of each arm's <true, true> batch kernel: instructions, stack frame,
# rsp references, calls, vzeroupper. Usage: spill_audit.sh BINARY
B=$1
objdump -d --no-show-raw-insn -M intel -C "$B" > /tmp/p1-audit.s
printf 'arm\tsymbol\tinsns\tframe_bytes\trsp_refs\tcalls\tvzeroupper\n'
for pair in "A:p1_screen::verbatim::process_chunk_slot8_avx2::<true, true>" \
  "C:p1_screen::variants::chunk::<0, true, true>" "V1:p1_screen::variants::chunk::<1, true, true>" \
  "V2:p1_screen::variants::chunk::<3, true, true>" "V3:p1_screen::variants::chunk::<4, true, true>" \
  "V4:p1_screen::variants::chunk::<7, true, true>" "V5:p1_screen::variants::chunk::<5, true, true>" \
  "V6:p1_screen::variants::chunk::<13, true, true>" "D16:p1_screen::variants::chunk::<21, true, true>" \
  "V3=V7(ICF):p1_screen::variants::chunk::<36, true, true>" \
  "V4=V8(ICF):p1_screen::variants::chunk::<39, true, true>" "V11:p1_screen::variants::chunk::<132, true, true>" "V12:p1_screen::variants::chunk::<135, true, true>" "V13:p1_screen::variants::chunk::<128, true, true>" "V14:p1_screen::variants::chunk_p::<0, true, true>" "V16:p1_screen::variants::chunk_p::<1, true, true>"; do
  arm=${pair%%:*}; sym=${pair#*:}
  awk -v s="<$sym>:" 'index($0,s){f=1;next} f&&/^$/{exit} f' /tmp/p1-audit.s > /tmp/p1-fn.s
  [ -s /tmp/p1-fn.s ] || continue
  n=$(grep -c '^ *[0-9a-f]*:' /tmp/p1-fn.s)
  fr=$(grep -m1 -o 'sub    rsp,0x[0-9a-f]*' /tmp/p1-fn.s | sed 's/.*,//'); fr=$((${fr:-0}))
  rs=$(grep -c 'rsp' /tmp/p1-fn.s); c=$(grep -c 'call ' /tmp/p1-fn.s); vz=$(grep -c vzeroupper /tmp/p1-fn.s)
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$arm" "$sym" "$n" "$fr" "$rs" "$c" "$vz"
done
