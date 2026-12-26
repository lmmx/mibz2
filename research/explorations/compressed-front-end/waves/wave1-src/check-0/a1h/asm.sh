set -e
python3 gen_asm.py; as a1.s -o a1.o; objcopy -O binary -j .text a1.o a1.bin; nm a1.o | sort > a1.sym
