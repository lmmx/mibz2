import sys
from pathlib import Path
import importlib.util

spec = importlib.util.spec_from_file_location("family", Path(__file__).parent.parent / 'strict_crc' / 'check.py')
family = importlib.util.module_from_spec(spec)
spec.loader.exec_module(family)

i = 0
for m, data, selectors in family.big_inputs():
    p = family.inverse(data)
    for j in selectors:
        (Path(sys.argv[1])/f'large{i:02d}').write_bytes(family.make(m, p, j)[0])
        i += 1
