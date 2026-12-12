#pragma once
#include "bzip_column.hpp"
#include <numeric>
#include <tuple>
#include <optional>
#include <utility>
#include <cstring>
#include <limits>
#include <cstdio>

// Input: maximal runs with cumulative coordinates, as in the journal's Column.
// A point of a Track of width w represents each of w parallel strings of rows.
namespace diag {
using std::vector;
using Bytes = vector<Byte>;
using Cuts = std::array<int,257>;
struct Track { int r[4], w; };
struct Patch { int row, value, copies; };
struct Stats {
    int arcs=0, pairs=0, triples=0, fourths=0, fragments=0, hits=0, competing=0;
    int terminal=0, discarded=0, edits=0, splits=0;
};
struct Plan {
    Cuts cuts{};
    vector<Patch> edits;
    Stats stats;
    bool unfinished=false;
    int output=0;
};
inline Cuts counts(const Column& c) {
    Cuts a{};
    for (auto t:c.runs) a[t.symbol+1]+=t.len;
    std::partial_sum(a.begin(),a.end(),a.begin());
    return a;
}
// Compose monotone partial translations, retaining intermediate coordinates.
inline vector<Track> extend(const vector<Track>& a, const vector<Track>& b, int k) {
    vector<Track> z;
    size_t j=0;
    for (const auto& t:a) {
        int x=t.r[k], end=x+t.w;
        while (j<b.size() && b[j].r[0]<end) {
            const auto& u=b[j];
            int y=u.r[0], hi=std::min(end,y+u.w), lo=std::max(x,y);
            if (lo<hi) {
                Track v=t;
                v.w=hi-lo;
                for (int h=0;h<=k;++h) v.r[h]+=lo-x;
                v.r[k+1]=u.r[1]+lo-y;
                z.push_back(v);
            }
            if (y+u.w>end) break;
            ++j;
        }
    }
    return z;
}
struct Hit { int row[5]; int a; int next=-1, prev=-1; };
inline Plan project(const Column& c, const Cuts& cuts) {
    Plan out;
    out.output=c.n;
    out.cuts=cuts;
    if (c.n<4) return out;
    auto& s=out.stats;
    vector<Track> d;
    for (auto t:c.runs) {
        int lo=std::max(t.source,cuts[t.symbol]), hi=std::min(t.source+t.len,cuts[t.symbol+1]);
        if (hi>lo) {
            d.push_back({{t.dest+lo-t.source,lo,0,0},hi-lo});
            s.pairs+=hi-lo;
        }
    }
    s.arcs=int(d.size());
    auto dd=extend(d,d,1);
    s.triples=int(dd.size());
    auto q=extend(dd,d,2);
    s.fourths=int(q.size());
    if (q.empty()) return out;
    // q is ordered by ALL four coordinates. Bucket cursors avoid a select index.
    Cuts it{};
    for (auto& u:q) {
        int a=int(std::upper_bound(cuts.begin(),cuts.end(),u.r[3])-cuts.begin())-1;
        ++it[a+1];
    }
    std::partial_sum(it.begin(),it.end(),it.begin());
    vector<Hit> hits;
    int f=0;
    for (const auto& t:c.runs) {
        int& j=it[t.symbol];
        int end=t.dest+t.len;
        while (j<int(q.size()) && q[j].r[3]<end) {
            auto& u=q[j];
            int lo=std::max(t.dest,u.r[3]), hi=std::min(end,u.r[3]+u.w);
            assert(lo<hi);
            ++s.fragments;
            for (int y=lo;y<hi;++y) {
                int x=t.source+y-t.dest;
                Hit h{{0,0,0,y,x},t.symbol};
                for (int k=0;k<3;++k) h.row[k]=u.r[k]+y-u.r[3];
                ++s.hits;
                if (h.row[1]==c.primary || h.row[2]==c.primary || y==c.primary) {
                    ++s.discarded;
                    continue;
                }
                hits.push_back(h);
            }
            if (hi<u.r[3]+u.w) break;
            ++j;
        }
    }
    // No inverse array. Only the hits participate in the overlap graph.
    vector<std::pair<int,int>> starts;
    for (int i=0;i<int(hits.size());++i) starts.emplace_back(hits[i].row[0],i);
    std::sort(starts.begin(),starts.end());
    for (int i=0;i<int(hits.size());++i) {
        auto& h=hits[i];
        for (int k=1;k<=4;++k) {
            int y=h.row[k];
            if (y==c.primary) break;
            auto p=std::lower_bound(starts.begin(),starts.end(),std::pair<int,int>{y,-1});
            if (p!=starts.end() && p->first==y) {
                h.next=p->second;
                assert(hits[h.next].prev==-1);
                hits[h.next].prev=i;
                ++s.competing;
                break;
            }
        }
    }
    // Cyclic components without a first candidate cannot meet the primary.
    vector<bool> take(hits.size());
    for (int i=0;i<int(hits.size());++i) if (hits[i].prev<0) {
        int wait=0;
        for (int j=i;j>=0;j=hits[j].next) {
            if (!wait) { take[j]=true; wait=5; }
            if (hits[j].next<0) break;
            int k=1;
            while (hits[j].row[k]!=hits[hits[j].next].row[0]) { ++k; assert(k<=4); }
            wait=std::max(0,wait-k);
        }
    }
    for (int i=0;i<int(hits.size());++i) if (take[i]) {
        auto& h=hits[i];
        int x=h.row[4];
        if (x==c.primary) { out.unfinished=true; ++s.terminal; continue; }
        while (cuts[f+1]<=x) ++f;
        out.edits.push_back({x,h.a,f});
        out.output+=f-1;
        ++s.edits;
    }
    return out;
}
} // namespace diag
