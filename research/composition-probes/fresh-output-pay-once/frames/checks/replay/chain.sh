#!/bin/bash
cd /tmp/claude-0/s/453378708451/scratchpad/check/replay
while pgrep -f "go.sh arms1" >/dev/null; do sleep 2; done
./go.sh arms2 out2 r7
