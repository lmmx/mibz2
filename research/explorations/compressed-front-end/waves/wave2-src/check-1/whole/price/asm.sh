set -e
cd "$(dirname "$0")"; python3 gen.py; as k.s -o k.o; objcopy -O binary -j .text k.o k.bin; nm k.o | sort > k.sym; wc -c k.bin
