claim: release-0-5-27-history
by: claude-code
outcome: partial
evidence: at v0.5.27 ea0bbacc on the i9-10900K: §5 bench-release-scaling/20261214T225722Z-ea0bbacc1cbf (release-scaling/run-20261214T225728Z.tar.gz, sha256 993cc6bd37a1f6191a790d0753f1f44527feecb11b13205a0c3fd6562158e29e, evidence f754af7a); bench-release-decode-parallel/20261214T230844Z-ea0bbacc1cbf (release-scaling/decode-parallel-20261214T230851Z.tar.gz, sha256 c7fff99b708dc70d8a29d1f6d6e5300470299a34c97d49b37792d445154c9b7d, evidence 1e5e37db); §5a bench-crossover/20261214T231611Z-ea0bbacc1cbf (crossover/run-20261214T231616Z.tar.gz, sha256 d5b4cd8b60be5e27b89ca6ef0d11275dc00ea31ffe70105b43d5facfb7d2f94b, evidence 286200ec); every digest verified against its receipt and sidecar

**What was read:** three post-tag runs, recorded on History.
- **§5 release scaling, the streaming reader `BzReader::parallel`:** 0.5.27 against 0.5.26 on Wikidata is within noise at every thread count, 1–20. 0.5.26 against 0.5.27 ranges from −2.3% (−8.4, +4.2) at 16T to +1.6% (−1.6, +5.0) at 20T, and every arm gave the same bytes.
  - The §3.5 preflight's 16T loss (1.0131) is not seen here. That is reported, not used: the preflight's frozen VALID FAIL and the owner's waiver (#3380) stand.
  - The record is `bench/release-scaling/2026-12-14-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.27/`.
- **Whole-output `decode_parallel`, each release's own:** 0.5.27 against 0.5.26 on Wikidata.
  - Faster beyond noise at 10T −6.8% (−9.6, −3.9), 12T −9.9%, 16T −10.0% and 20T −10.2% (up to 2,404 MB/s, against 2,159).
  - Within noise at 1–8T; 4T is +1.4% (−1.0, +3.8). Peak memory is −1.1 to +6.9 MiB.
  - The record is `bench/release-decode-parallel/2026-12-14-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.27/`.
- **§5a crossover, arm over shipped wall:** team2 ranges 1.495–5.505 and team3 2.276–3.512, and every interval lies wholly above 1 at every count from 4 to 20T. Under the frozen §5a rule, **the team threshold does not move**.
  - `workers-w` is 1.463 at 4T, 0.985 [0.963, 1.008] at 5T, 1.639–1.736 at 6–7T, 1.014–1.098 at 8–12T, and 1.169–1.173 at 16–20T. These figures are reported only.
  - The architecture panel exited 1, reported only, as for 0.5.26; the plan panel stands.

**What's next:**
- after the site deploys, check the Release scaling and Whole-output views open on 0.5.27 in a fresh and a returning profile;
- read back `bench-release-in-memory` (running at 638a3bf1), record it in `bench/release-in-memory/`, and verify the In-memory reader view live.

**Incidents:** none
