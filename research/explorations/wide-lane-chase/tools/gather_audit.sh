B=$1
S=0x$(nm -C $B | grep run_out_u16_gather16 | awk '{print $1}')
objdump -d --no-show-raw-insn -M att --start-address=$S --stop-address=$((S+6000)) $B > /tmp/claude-0/s/892214026062/scratchpad/g.asm
first=$(grep -n vpgatherdd /tmp/claude-0/s/892214026062/scratchpad/g.asm | head -1 | cut -d: -f1)
last=$(grep -n vpgatherdd /tmp/claude-0/s/892214026062/scratchpad/g.asm | tail -1 | cut -d: -f1)
reg=$(sed -n "${first},$((last+12))p" /tmp/claude-0/s/892214026062/scratchpad/g.asm)
echo "$B: gathers $(echo "$reg" | grep -c vpgatherdd), insns $(echo "$reg" | wc -l), rsp ops $(echo "$reg" | grep -c '(%rsp)'), of which vector step-buffer stores $(echo "$reg" | grep '(%rsp)' | grep -c 'vmovdq[ua]  *%ymm[0-9]*,0x[0-9a-f]*(%rsp)'), other: $(echo "$reg" | grep '(%rsp)' | grep -v 'vmovdq[ua]  *%ymm[0-9]*,0x[0-9a-f]*(%rsp)' | tr -s ' ' | cut -f2 | tr '\n' ';')"
