"""R4 lyndon-thin-predictor: grid-edge extension of realise.py (best fit policies sat at WLO = 12, A = 1.0).
usage: python3 realise_edge.py ARM NPZDIR OUT.json fit_ids...   (then realise.py eval ARM NPZDIR OUT.json held_ids)"""
import sys
import itertools
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R4/lyndon-thin-predictor')
import realise  # noqa: E402
realise.GRID = list(itertools.product(tuple(range(9, 17)), (1, 2), (0.8, 0.9, 1.0), (0.0, 1.0), (64, realise.INF)))
realise.search(sys.argv[1], sys.argv[2], sys.argv[3], [int(x) for x in sys.argv[4:]])
