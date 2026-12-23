// C++17. Model the *inputs* to a sparse RLE1 constructor after Pass 1.
// Stable indexes, no pointers into growing vectors. All rows fit in u32.
#pragma once
#include <algorithm>
#include <array>
#include <cassert>
#include <cstdint>
#include <limits>
#include <vector>

using R = uint32_t;
using B = uint8_t;
using Bytes = std::vector<B>;
template<class T> using Table = std::array<T, 256>;
constexpr R end_queue = UINT32_MAX, chunk = 1008;

struct Strip { R x, thin_a, width; B a; };
struct Page { uint16_t low[1024]; R next = end_queue; };

struct Split {
    std::array<R,257> c{};
    Table<R> thin{}, head{}, tail{};
    std::vector<Page> pages;
    std::vector<Table<R>> cuts;
    std::vector<Strip> strips;
    R m = 0;

    Split(const Bytes &l, R p) {
        head.fill(end_queue);
        for (B a:l) ++c[a+1];
        for (R a=0; a<256; ++a) c[a+1]+=c[a];
        for (R i=0; i<l.size();) {
            B a=l[i];
            R j=i+1;
            while (j<l.size() && l[j]==a) ++j;
            auto retain = [&] {
                if (m && !(m & 65535)) cuts.push_back(thin);
                if (thin[a]%chunk==0) {
                    R page=pages.size();
                    if (!thin[a]) head[a]=page;
                    else pages[tail[a]].next=page;
                    tail[a]=page;
                    pages.emplace_back();
                }
                pages[tail[a]].low[thin[a]++ % chunk]=uint16_t(m++);
            };
            auto strip = [&](R x, R y) {
                if (y>x) strips.push_back({x,thin[a],y-x,a});
            };
            if (j-i<=16) { for (R k=i; k<j; ++k) retain(); }
            else if (i<=p && p<j) { strip(i,p); retain(); strip(p+1,j); }
            else strip(i,j);
            i=j;
        }
    }
};

struct Event { R row; B from, count; };
struct Slice { R id, before; };
struct Stats { uint64_t ranks=0, selects=0, probes=0, buckets=0; };
template<bool count>
struct Index {
    const Split &s;
    std::vector<R> removed;
    Table<std::vector<Slice>> by;
    Table<std::vector<R>> pages;
    Table<R> lo{}, hi{};
    std::vector<Event> edits;
    Stats stats{};
    explicit Index(const Split &s): s(s) {}

    void build() {
        removed.clear();
        edits.clear();
        for (R a=0; a<256; ++a) {
            by[a].clear();
            pages[a].clear();
            for (R i=s.head[a]; i!=end_queue; i=s.pages[i].next)
                pages[a].push_back(i);
        }
        Table<R> mass{};
        R total=0;
        for (R i=0; i<s.strips.size(); ++i) {
            const auto &v=s.strips[i];
            removed.push_back(total);
            by[v.a].push_back({i,mass[v.a]});
            mass[v.a]+=v.width;
            total+=v.width;
        }
    }

    // First index whose predicate is false. Count comparisons, not loads.
    template<class Test>
    R lower(R n, Test test) {
        R l=0;
        while (l<n) {
            if constexpr (count) ++stats.probes;
            R m=(l+n)/2;
            if (test(m)) l=m+1;
            else n=m;
        }
        return l;
    }
    R bucket(R x) {
        if constexpr (count) ++stats.buckets;
        return lower(256,[&](R a){return s.c[a+1]<=x;});
    }
    R thin(R a, R k) {
        R ep=lower(s.cuts.size(),[&](R j){return s.cuts[j][a]<=k;});
        return (ep<<16) + s.pages[pages[a][k/chunk]].low[k%chunk];
    }
    R rank(R a, R x) {
        if constexpr (count) ++stats.ranks;
        R i=lower(removed.size(),[&](R j){return s.strips[j].x<x;});
        R gone=0, mine=0;
        if (i) {
            const auto &u=s.strips[i-1];
            gone=removed[i-1]+std::min(x-u.x,u.width);
            R t=lower(by[a].size(),[&](R j){return by[a][j].id<i;});
            if (t) {
                const auto &v=by[a][t-1];
                const auto &w=s.strips[v.id];
                mine=v.before+std::min(x-w.x,w.width);
            }
        }
        return mine + lower(s.thin[a],[&](R j){return thin(a,j)<x-gone;});
    }
    R select(R a, R k) {
        if constexpr (count) ++stats.selects;
        R t=lower(by[a].size(),[&](R j){
            auto u=by[a][j];
            return s.strips[u.id].thin_a+u.before<=k;
        });
        if (t) {
            const auto &v=by[a][t-1];
            const auto &w=s.strips[v.id];
            k-=v.before;
            if (k<w.thin_a+w.width) return w.x+k-w.thin_a;
            k-=w.width;
        }
        R r=thin(a,k);
        R i=lower(removed.size(),[&](R j){return s.strips[j].x-removed[j]<=r;});
        return i ? r+removed[i-1]+s.strips[i-1].width : r;
    }
    bool construct() {
        build();
        for (R a=0; a<256; ++a) {
            R l=s.c[a], h=s.c[a+1];
            for (int d=0; d<3 && l<h; ++d) {
                l=s.c[a]+rank(a,l);
                h=s.c[a]+rank(a,h);
            }
            lo[a]=l;
            hi[a]=h;
        }
        for (R a=0; a<256; ++a) for (R i=lo[a]; i<hi[a]; ++i) {
            R x=i;
            for (int j=1; j<=4; ++j) {
                x=select(a,x-s.c[a]);
                // The first three successors are known to emit a.
                if (j==1 && lo[a]<=x && x<hi[a]) return false;
            }
            R b=bucket(x);
            if (lo[b]<=x && x<hi[b]) return false;
            edits.push_back({x,B(a),B(b)});
        }
        return true;
    }
};
