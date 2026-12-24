"""kempa-lz: aggregate counts18.json (17 blocks) into summary17.txt. usage: python3 -B summarize17.py > summary17.txt"""
import json

HERE = "/home/user/mibz2/research/inversion-discovery/rounds/R1/kempa-lz"
o = json.load(open(f"{HERE}/counts18.json"))
N = sum(b['n'] for b in o); R = sum(b['r'] for b in o); Z = sum(b['z'] for b in o); V = sum(b['v'] for b in o); M = sum(b['m_open'] for b in o)
print('17 blocks: n %d r %d (n/r %.2f) m %d z %d (n/z %.2f) v %d; lcs verify bad total %d; lcs_max %d' % (N, R, N / R, M, Z, N / Z, V, sum(b['lcs_verify_bad'] for b in o), max(b['lcs_max'] for b in o)))
print('residual walk lengths, mean per item (forward = Psi from floor sample; backward = LF from ceil sample):')
for t in ['2', '4', '8', '16', '32', '64']:
    s = {k: sum(b['res'][t][k] for b in o) for k in o[0]['res'][t]}
    print(' tau %2s: lz fwd %.3f bwd %.3f | lex fwd %.3f bwd %.3f | lex-source SA %.3f | run-head SA %.3f | (tau-1)/2 = %.1f' % (t, s['lz_fwd'] / (Z - len(o)), s['lz_bwd'] / (Z - len(o)), s['lex_fwd'] / (V - len(o)), s['lex_bwd'] / (V - len(o)), s['lex_src_sa'] / (V - len(o)), s['head_sa'] / R, (int(t) - 1) / 2))
print('h(x) = LF steps to a run head: mean over rows (weighted by n) %.1f' % (sum(b['h_mean'] * b['n'] for b in o) / N))
for beta in ['4', '8', '16', '32', '64']:
    nb = sum(b['blockdist'][beta]['blocks'] for b in o); sd = sum(b['blockdist'][beta]['sum_dist'] for b in o); z0 = sum(b['blockdist'][beta]['zero'] for b in o); nh = sum(b['blockdist'][beta]['rows_near_heads'] for b in o)
    print(' s7.3 beta %2s: n/beta blocks %d, mean block LF-distance %.1f, zero-distance share %.3f, rows within beta-1 of a run head (SA queries for boundary-window minima) %.4f n' % (beta, nb, sd / nb, z0 / nb, nh / N))
for t in ['4', '8', '16', '32']:
    S = sum(b['sync'][t]['S'] for b in o); d2 = sum(b['sync'][t]['d_2tau'] for b in o); d3 = sum(b['sync'][t]['d_3tau'] for b in o); per = sum(b['sync'][t]['periodic_positions'] for b in o)
    print(' sync tau %2s: |S|/n %.4f (2/(tau+1) = %.4f), |S|/m %.3f, F-side classes d_2tau/n %.4f d_3tau/n %.4f, periodic positions %d' % (t, S / N, 2 / (int(t) + 1), S / M, d2 / N, d3 / N, per))
print('Qsum/K (Kempa own R_tau construction Psi queries / |R_tau|):', {t: round(sum(b['Qsum'][t] for b in o) / sum(b['K'][t] for b in o), 3) for t in ['2', '4', '8', '16', '32', '64']})
