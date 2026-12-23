#!/bin/sh
# rsp references on each arm's thin path (from the `w <= 16` compare to the back branch after
# the queue store), <true, true> kernels. Usage: thin_audit.sh BINARY
objdump -d --no-show-raw-insn -M intel -C "$1" > /tmp/p1-thin.s
printf 'arm\tthin_path_lines\trsp_refs\n'
for pair in "A:verbatim::process_chunk_slot8_avx2::<true, true>" "C:variants::chunk::<0, true, true>" \
  "V1:variants::chunk::<1, true, true>" "V2:variants::chunk::<3, true, true>" "V3:variants::chunk::<36, true, true>" \
  "V4:variants::chunk::<39, true, true>" "V11:variants::chunk::<132, true, true>" "V12:variants::chunk::<135, true, true>" \
  "V13:variants::chunk::<128, true, true>" "V14:variants::chunk_p::<0, true, true>" "V16:variants::chunk_p::<1, true, true>"; do
  arm=${pair%%:*}; sym=${pair#*:}
  awk -v s="<p1_screen::$sym>:" 'index($0,s){f=1;next} f&&/^$/{exit} f' /tmp/p1-thin.s |
    awk '/(cmp +[a-z0-9]+,0x11)/{f=1} f{print} f&&/vmovdqu/{g=1} g&&/(jmp|jb|jae) /{exit}' > /tmp/p1-thin1.s
  printf '%s\t%s\t%s\n' "$arm" "$(wc -l < /tmp/p1-thin1.s)" "$(grep -c rsp /tmp/p1-thin1.s)"
done
