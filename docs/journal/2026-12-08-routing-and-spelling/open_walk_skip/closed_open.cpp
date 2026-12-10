// "Closed Open": Open's endpoint induction run to completion (LIMIT = 0), with
// array-based side lists and rule records only, then emission by expanding the
// one surviving rule with first-occurrence copies. No retained rows, wiring,
// edge table, anchors, slabs or dictionary interning exist in this decoder.
//
// Elimination (eliminate): identical decisions to lane_dictionary.hpp's loop,
// which reproduces src/open/endpoint.rs. Each node is in two doubly linked lists
// (source order, destination order). A step compares the two tails, appends one
// rule record (left, right, length) when both words are nonempty, moves the
// loser after the winner in the loser's list and shrinks the winner. There are
// no inline payloads: words are never built during induction.
//
// Emission (emit): the surviving gap's rule plus the primary's letter is the
// block. A rule is expanded once, at its first occurrence, which records its
// output offset; every later occurrence is one memcpy from there (a long rule
// opens exactly once, as in the 20:28 copy census). Rules of length <= 16 are
// always spelled by expansion. The output is compared with the text from psi.
//
// Both phases are separate noinline functions so Callgrind can collect each
// alone (--toggle-collect='eliminate*' or 'emit*').
// Usage: closed_open LIMIT WINDOW...   (LIMIT 0 only checks output; >0 counts)
#include "bzip_column.hpp"
#include <cassert>
#include <cstdio>
#include <cstring>
#include <fstream>
#include <numeric>
#include <vector>
using std::vector;
using U32 = std::uint32_t;

struct Node { int w, id; int next[2], prev[2]; };
struct Rule { int x, y, len; };

static long long g_steps = 0;

__attribute__((noinline)) int eliminate(vector<Node>& nd, int tail0, int tail1, int n, vector<Rule>& r) {
    int tail[2] = {tail0, tail1};
    auto unlink = [&](int v, int s) {
        int p = nd[v].prev[s], q = nd[v].next[s];
        if (p >= 0) nd[p].next[s] = q;
        if (q >= 0) nd[q].prev[s] = p; else tail[s] = p;
    };
    long long steps = 0;
    for (int rem = n; rem;) {
        int x = tail[0], y = tail[1];
        Node &a = nd[x], &b = nd[y];
        int s = a.w <= b.w ? 0 : 1, loser = s ? y : x, winner = s ? x : y;
        rem -= nd[loser].w;
        ++steps;
        int id = a.id, jd = b.id, joined;
        if (!id || !jd) joined = id + jd;
        else { r.push_back({id, jd, r[id].len + r[jd].len}); joined = int(r.size()) - 1; }
        nd[loser].id = joined;
        // the loser is the tail of side s: move it to just after the winner there
        unlink(loser, s);
        int q = nd[winner].next[s];
        nd[loser].prev[s] = winner; nd[loser].next[s] = q;
        nd[winner].next[s] = loser;
        if (q >= 0) nd[q].prev[s] = loser; else tail[s] = loser;
        nd[winner].w -= nd[loser].w;
        if (!nd[winner].w) { unlink(winner, 0); unlink(winner, 1); }
    }
    g_steps += steps;
    return tail[0];
}

__attribute__((noinline)) void emit(const vector<Rule>& r, int root, Byte last, Byte* out, vector<int>& first) {
    // explicit stack of rules to open; first[j] = output offset of j's first occurrence, or -1
    long at = 0;
    vector<int> stack; stack.reserve(256);
    stack.push_back(root);
    while (!stack.empty()) {
        int j = stack.back(); stack.pop_back();
        if (j <= 256) { out[at++] = Byte(j - 1); continue; }
        const Rule& q = r[j];
        if (first[j] >= 0) { std::memcpy(out + at, out + first[j], q.len); at += q.len; continue; }
        if (q.len > 16) first[j] = int(at);
        stack.push_back(q.y); stack.push_back(q.x);
    }
    out[at] = last;
}

int main(int argc, char** argv) {
    if (argc < 3) return 2;
    int LIMIT = std::atoi(argv[1]);
    unsigned long long blocks = 0, rows = 0, runs = 0, joins = 0, nodes_total = 0, retained = 0;
    for (int f = 2; f < argc; ++f) {
        std::ifstream src(argv[f], std::ios::binary);
        vector<Byte> data((std::istreambuf_iterator<char>(src)), {});
        Reader in{data, 0};
        std::uint64_t win = 0;
        while (in.bit + 48 < data.size() * 8) {
            win = ((win << 1) | in.read(1)) & 0xffffffffffffULL;
            if (win != 0x314159265359ULL) continue;
            Column c;
            try { c = unpack(in); } catch (Incomplete&) { break; }
            win = 0;
            if (c.n < 65536) continue;
            ++blocks; rows += c.n; runs += c.runs.size();
            // nodes: thick strips (all runs when LIMIT = 0), split around the primary
            struct Strip { int w, id, src, dst; };
            vector<Strip> st;
            for (auto q : c.runs) {
                if (q.len > LIMIT) {
                    auto strip = [&](int start, int m) { if (m) st.push_back({m, q.symbol + 1, q.source + start, q.dest + start}); };
                    int p = c.primary - q.source;
                    if (p < 0 || p >= q.len) strip(0, q.len);
                    else { strip(0, p); strip(p + 1, q.len - p - 1); ++retained; }
                } else retained += q.len;
            }
            int ns = int(st.size());
            // side order 0 = by source, 1 = by destination, with gap nodes (id 0) between,
            // and gaps of one side placed at the head of the other side, as in lane_dictionary.hpp
            vector<Node> nd;
            vector<int> seq[2], gapl[2];
            for (int i = 0; i < ns; ++i) nd.push_back({st[i].w, st[i].id, {-1, -1}, {-1, -1}});
            vector<int> order(ns); std::iota(order.begin(), order.end(), 0);
            for (int s : {0, 1}) {
                if (s) std::stable_sort(order.begin(), order.end(), [&](int x, int y) { return st[x].dst < st[y].dst; });
                int at = 0;
                auto gap = [&](int stop) {
                    if (stop > at) { int g = int(nd.size()); nd.push_back({stop - at, 0, {-1, -1}, {-1, -1}}); seq[s].push_back(g); gapl[1 - s].push_back(g); }
                };
                for (int i : order) { int begin = s ? st[i].dst : st[i].src; gap(begin); seq[s].push_back(i); at = begin + st[i].w; }
                gap(c.n);
            }
            int tail[2];
            for (int s : {0, 1}) {
                vector<int> v = gapl[s]; v.insert(v.end(), seq[s].begin(), seq[s].end());
                for (size_t k = 0; k < v.size(); ++k) {
                    nd[v[k]].prev[s] = k ? v[k - 1] : -1;
                    nd[v[k]].next[s] = k + 1 < v.size() ? v[k + 1] : -1;
                }
                tail[s] = v.back();
            }
            nodes_total += nd.size();
            vector<Rule> r(257, Rule{0, 0, 1});
            r.reserve(257 + 2 * nd.size());
            int last = eliminate(nd, tail[0], tail[1], c.n, r);
            joins += r.size() - 257;
            if (LIMIT == 0) {
                int root = nd[last].id;
                assert(nd[last].prev[0] < 0 && r[root].len == c.n - 1);
                vector<int> psi(c.n); vector<Byte> L(c.n);
                for (auto q : c.runs) for (int i = 0; i < q.len; ++i) { psi[q.dest + i] = q.source + i; L[q.source + i] = Byte(q.symbol); }
                vector<Byte> text(c.n);
                for (long i = 0, row = c.primary; i < c.n; ++i) { row = psi[row]; text[i] = L[row]; }
                vector<Byte> out(c.n);
                vector<int> first(r.size(), -1);
                emit(r, root, L[c.primary], out.data(), first);
                if (std::memcmp(out.data(), text.data(), c.n)) { std::fprintf(stderr, "mismatch in block %llu\n", blocks); return 1; }
            }
        }
    }
    std::printf("LIMIT %d: blocks %llu rows %llu runs %llu nodes %llu retained %llu steps %lld joins %llu%s\n",
                LIMIT, blocks, rows, runs, nodes_total, retained, g_steps, joins,
                LIMIT == 0 ? " output checked on every block" : "");
    return 0;
}
