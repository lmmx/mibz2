"""Self-test of e2_lyndon.duval against the naive longest-Lyndon-prefix factorisation (3000 random strings)."""
import random, sys
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R1/lyndon-cycle-splitting')
from e2_lyndon import duval


def is_lyndon(w):
    return all(w < w[i:] + w[:i] for i in range(1, len(w))) if len(w) > 1 else True


def naive(s):
    out, i = [], 0
    while i < len(s):
        best = 1
        for l in range(1, len(s) - i + 1):
            if is_lyndon(s[i:i + l]):
                best = l
        out.append((i, best))
        i += best
    return out


random.seed(3)
bad = sum(duval(s) != naive(s) for s in (bytes(random.choice(b'abc') for _ in range(random.randint(1, 12))) for _ in range(3000)))
print('duval self-test: 3000 strings,', bad, 'mismatches')
