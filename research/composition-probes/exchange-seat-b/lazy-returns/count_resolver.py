"""Count original GCC instructions in the marked x86-64 resolver only."""
from pathlib import Path
import re

def instrument(asm: Path):
    lines = asm.read_text().splitlines()
    markers = [i for i,line in enumerate(lines) if '# count_lazy_resolver' in line]
    if len(markers) != 1:
        raise ValueError(f'expected one out-of-line resolver, got {len(markers)}')
    mark, = markers
    start = max(i for i in range(mark) if lines[i].strip().endswith('@function'))
    end = next(i for i in range(mark,len(lines)) if lines[i].lstrip().startswith('.size ' ) or lines[i].lstrip().startswith('.size\t'))
    # Count whole basic blocks. Calls are boundaries, so only instructions
    # executed before the transfer are charged. Labels start a fresh block.
    # -mno-red-zone makes the push below RSP safe. No injected instruction
    # changes registers or condition flags observable by the original program.
    output = lines[:start]
    chunk = []
    def flush():
        instructions = [i for i,s in enumerate(chunk)
                        if s.strip() and s.strip()[0] not in '.#' and not s.endswith(':')]
        if instructions:
            i = instructions[0]
            output.extend(chunk[:i])
            output.extend(['\tpushfq', f'\taddq ${len(instructions)}, resolve_ir(%rip)', '\tpopfq'])
            output.extend(chunk[i:])
        else:
            output.extend(chunk)
        chunk.clear()
    for line in lines[start:end]:
        if line.endswith(':'):
            flush()
        chunk.append(line)
        if re.match(r'^\s*(?:j\w+|ret\w*|call\w*|loop\w*)\b', line):
            flush()
    flush()
    asm.write_text('\n'.join(output + lines[end:])+'\n')
