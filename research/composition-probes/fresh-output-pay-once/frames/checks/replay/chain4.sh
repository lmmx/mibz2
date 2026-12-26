#!/bin/bash
cd /tmp/claude-0/s/453378708451/scratchpad/check/replay
while pgrep -f "go.sh arms3" >/dev/null; do sleep 2; done
./go.sh arms5 out5 r9; ./go.sh arms4 out4 r8; touch alldone
