import subprocess, sys, random, hashlib, os

S = sys.argv[1]
repo = sys.argv[2]
files = subprocess.run(
    ["git", "-C", repo, "ls-files", "-z", "*.md", "*.rs", "*.py", "*.toml"],
    capture_output=True,
    check=True,
).stdout.split(b"\0")
src = b"".join(open(os.path.join(repo, f.decode()), "rb").read() for f in files if f)
N = 51_200_000
T = (src * (N // len(src) + 1))[:N]


def bz(b):
    return subprocess.run(["bzip2", "-9", "-c"], input=b, capture_output=True, check=True).stdout


def multi(sz, k):
    return b"".join(bz(T[i * sz : (i + 1) * sz]) for i in range(k))


out = {
    "m_small_200": multi(32 * 1024, 200),
    "m_256k_200": multi(256 * 1024, 200),
    "m_pbzip2_56": multi(900_000, 56),
    "s_text": bz(T),
    "s_random": bz(random.Random(0).randbytes(8 * 1024 * 1024)),
}
for k, v in out.items():
    open(f"{S}/corp/{k}.bz2", "wb").write(v)
    d = subprocess.run(["bzip2", "-dc"], input=v, capture_output=True, check=True).stdout
    open(f"{S}/corp/{k}.sha", "w").write(hashlib.sha256(d).hexdigest())
    print(k, len(v), len(d), hashlib.sha256(v).hexdigest()[:16])
