#pragma once
#include <bits/stdc++.h>
#if defined(__BMI2__) || defined(__PCLMUL__)
#include <immintrin.h>
#endif
// Simultaneous products on 64 time positions. Each entry is one bit per time.
namespace action {
using namespace std;
using U = uint64_t;
inline U deposit(U v, U m) {
#ifdef __BMI2__
    return _pdep_u64(v, m);
#else
    U a = 0;
    for (; m; m &= m - 1, v >>= 1)
        if (v & 1)
            a |= m & -m;
    return a;
#endif
}
inline U carry(U flags, U values) {
    U x = flags & values, h = ~flags;
    return x | (h & ((h + (x << 1)) ^ h));
}
inline U parity(U x) {
#ifdef __PCLMUL__
    return _mm_cvtsi128_si64(
        _mm_clmulepi64_si128(_mm_cvtsi64_si128(x), _mm_set1_epi64x(-1), 0));
#else
    return carry(x, deposit(0x5555555555555555ULL, x));
#endif
}
template <int P> using Label = array<U, P>;
template <int K> using Map = array<Label<K>, K>;
template <int P> constexpr Label<P> period() {
    Label<P> y{};
    for (int i = 0; i < 64; i++)
        y[(i + 1) % P] |= U(1) << i;
    return y;
}
template <int P> inline Label<P> cyclic(U x) {
    static constexpr auto z = period<P>();
    Label<P> a{};
    U used = 0;
    for (int i = 1; i < P; i++)
        used |= a[i] = carry(x, deposit(z[i], x));
    a[0] = ~used;
    return a;
}
template <int K> inline Map<K> identity() {
    Map<K> y{};
    for (int i = 0; i < K; i++)
        y[i][i] = ~U(0);
    return y;
}
template <int K> inline Map<K> times(const Map<K> &a, const Map<K> &b) {
    Map<K> c{};
    for (int i = 0; i < K; i++)
        for (int k = 0; k < K; k++)
            for (int j = 0; j < K; j++)
                c[i][j] |= a[i][k] & b[k][j];
    return c;
}
template <int K> inline Map<K> inverse(const Map<K> &p) {
    Map<K> c{};
    for (int i = 0; i < K; i++)
        for (int j = 0; j < K; j++)
            c[j][i] = p[i][j];
    return c;
}
template <int K> inline Map<K> previous(const Map<K> &p) {
    Map<K> c{};
    for (int i = 0; i < K; i++)
        for (int j = 0; j < K; j++)
            c[i][j] = (p[i][j] << 1) | (i == j);
    return c;
}
template <int K> inline Map<K> select(U keep, const Map<K> &a, const Map<K> &b) {
    Map<K> c{};
    for (int i = 0; i < K; i++)
        for (int j = 0; j < K; j++)
            c[i][j] = (a[i][j] & keep) | (b[i][j] & ~keep);
    return c;
}
inline Map<3> permutations3(const Map<3> &t) {
    // f(i) = sign*i + b mod 3.
    U pos = (t[0][0] & t[1][1]) | (t[0][1] & t[1][2]) | (t[0][2] & t[1][0]);
    U neg = parity(~pos);
    U plus = (~neg & t[0][1]) | (neg & t[0][2]);
    U minus = (neg & t[0][1]) | (~neg & t[0][2]);
    auto p = cyclic<3>(plus), q = cyclic<3>(minus);
    Label<3> s{};
    for (int i = 0; i < 3; i++)
        for (int j = 0; j < 3; j++)
            s[(i - j + 3) % 3] |= p[i] & q[j];
    Map<3> y{};
    for (int i = 0; i < 3; i++)
        for (int j = 0; j < 3; j++)
            y[i][j] = (s[(j - i + 3) % 3] & ~neg) | (s[(6 - j - i) % 3] & neg);
    return y;
}
inline Map<4> permutations4(const Map<4> &t) {
    // f(x)=A*x+b over GF(2)^2. The linear part permutes {1,2,3}.
    Map<3> d{};
    for (int i = 1; i < 4; i++)
        for (int j = 1; j < 4; j++)
            for (int b = 0; b < 4; b++)
                d[i - 1][j - 1] |= t[0][b] & t[i][j ^ b];
    auto a = permutations3(d);
    Map<4> lin = identity<4>();
    for (int i = 1; i < 4; i++)
        for (int j = 1; j < 4; j++)
            lin[i][j] = a[i - 1][j - 1];
    Label<4> dh{};
    for (int i = 1; i < 4; i++)
        for (int j = 1; j < 4; j++)
            dh[i] |= lin[i][j] & t[0][j];
    U p = parity(dh[1] | dh[3]), q = parity(dh[2] | dh[3]);
    Label<4> s{~p & ~q, p & ~q, ~p & q, p & q};
    Map<4> y{};
    for (int i = 0; i < 4; i++)
        for (int j = 0; j < 4; j++)
            for (int k = 0; k < 4; k++)
                y[i][j] |= s[i ^ k] & lin[k][j];
    return y;
}
inline Map<2> all2(const Map<2> &t) {
    U f = t[0][1], g = t[1][1];
    U reset = ~(f ^ g);
    U z = parity(f & ~reset);
    U a = z ^ carry(reset, f ^ z), b = a ^ ((reset & -reset) - 1);
    return {{{~a, a}, {~b, b}}};
}
// Products of arbitrary total maps on at most four points.
template <int K> inline Map<K> all(const Map<K> &t) {
    static_assert(K >= 1 && K <= 4);
    if constexpr (K == 1)
        return identity<1>();
    else if constexpr (K == 2)
        return all2(t);
    else {
        U perm = ~U(0);
        for (int i = 0; i < K; i++) {
            U hit = 0;
            for (int j = 0; j < K; j++)
                hit |= t[j][i];
            perm &= hit;
        }
        auto a = select<K>(perm, t, identity<K>());
        Map<K> p;
        if constexpr (K == 3)
            p = permutations3(a);
        else
            p = permutations4(a);
        if (!~perm)
            return p;
        auto m = times<K>(times<K>(previous<K>(p), t), inverse<K>(p));
        // At each singular map choose a missing image. Keep this choice
        // until the next singular map. Swap it with the last name.
        Map<K> b = identity<K>();
        U left = ~perm;
        for (int j = 0; j < K - 1; j++) {
            U lost = left;
            for (int i = 0; i < K; i++)
                lost &= ~m[i][j];
            left ^= lost;
            U move = carry(~perm, lost);
            b[j][K - 1] = b[K - 1][j] = move;
            b[j][j] ^= move;
            b[K - 1][K - 1] ^= move;
        }
        auto h = times<K>(times<K>(previous<K>(b), m), b);
        U first = (~perm) & (perm + 1);
        U after = ~(first - 1);
        Map<K> z;
        for (int i = 0; i < K; i++)
            for (int j = 0; j < K; j++)
                z[i][j] = carry(first, h[i][j]) | ((i == j) ? ~after : 0);
        auto small = identity<K - 1>();
        for (int i = 0; i < K - 1; i++)
            for (int j = 0; j < K - 1; j++)
                small[i][j] = (h[i][j] & ~first) | ((i == j) ? first : 0);
        auto lower = all<K - 1>(small);
        auto lift = identity<K>();
        for (int i = 0; i < K - 1; i++)
            for (int j = 0; j < K - 1; j++)
                lift[i][j] = lower[i][j];
        return times<K>(times<K>(z, lift), times<K>(b, p));
    }
}
// Input j[d] is the mask of jump d, with j[0] denoting a hole.
// m possible countdown states. Even m=5 has only a cyclic unit group.
template <int K> inline Map<K> countdown(const Label<K + 1> &j) {
    static_assert(2 <= K && K <= 5);
    if constexpr (K == 2) {
        Map<2> x{{{j[1] | j[0], j[2]}, {~j[0], j[0]}}};
        return all2(x);
    } else {
        auto c = cyclic<K>(j[K]);
        U cut = ~(j[K] | j[0]);
        Label<K> prior{}, tail{};
        for (int i = 0; i < K; i++)
            prior[i] = carry(cut, c[i]);
        prior[0] |= (cut & -cut) - 1;
        // tail at a singular jump is zero, previous rotations are used below.
        for (int i = 0; i < K; i++)
            for (int u = 0; u < K; u++)
                tail[(i - u + K) % K] |= c[i] & prior[u];
        auto small = identity<K - 1>();
        U first = cut & -cut, rest = cut ^ first;
        // Rotation distance between consecutive short jumps.
        Label<K> delta{};
        for (int i = 0; i < K; i++)
            delta[i] = (tail[i] << 1) | (i == 0);
        // First such jump acts on the entire K-set. Every later one
        // sees just K-1 labels after the previous short jump.
        Map<K> head{};
        U seen = ~(first - 1);
        for (int i = 0; i < K; i++) {
            head[i][i] = ~seen;
            for (int z = 0; z < K - 1; z++) {
                U image = delta[(i - z - 1 + K) % K] | (delta[i] & j[z + 1]);
                head[i][z] |= carry(first, image);
                if (i < K - 1)
                    small[i][z] = (small[i][z] & ~rest) | (image & rest);
            }
        }
        Map<K> lift = identity<K>();
        auto a = all<K - 1>(small);
        for (int i = 0; i < K - 1; i++)
            for (int z = 0; z < K - 1; z++)
                lift[i][z] = a[i][z];
        auto v = times<K>(head, lift);
        Map<K> r{};
        for (int i = 0; i < K; i++)
            for (int z = 0; z < K; z++)
                for (int d = 0; d < K; d++)
                    r[i][z] |= tail[d] & v[i][(z + d) % K];
        return r;
    }
}
} // namespace action
