#pragma once
// Canonical complete codebooks, trusted native scanner records only.
#include <algorithm>
#include <array>
#include <cassert>
#include <cstdint>
#include <fstream>
#include <iostream>
#include <limits>
#include <vector>
using namespace std;
using U=uint32_t;
using L=uint64_t;
constexpr U none=numeric_limits<U>::max();

struct Bits {
    vector<unsigned char> bytes;
    U bit(U pos) const { return (bytes.at(pos/8)>>(7-pos%8))&1; }
};

U le(istream& in,U n) {
    U x=0;
    for (U k=0;k<n;++k) {
        int b=in.get(); assert(b>=0); x|=U(b)<<(8*k);
    }
    return x;
}

struct Node {
    U child[2]={0,0},symbol=none,len=0,kind=none;
};

struct Book {
    vector<Node> tree{1};
    // A node can stop the first pass iff all its leaves have identical length
    // and the same action (end flag, optionally both run digits).
    void prune(U id,U depth) {
        auto &t=tree[id];
        if (t.symbol!=none) { assert(t.len==depth); return; }
        assert(t.child[0] && t.child[1]); // complete used dictionaries on this pin
        for (U c:t.child) prune(c,depth+1);
        const auto &a=tree[t.child[0]], &b=tree[t.child[1]];
        if (a.len==b.len && a.kind==b.kind) { t.len=a.len; t.kind=a.kind; }
    }
    explicit Book(const vector<U>& lens,bool digits=true) {
        if (lens[0]==0) { assert(!*max_element(lens.begin(),lens.end())); return; }
        U code=0, used=0;
        for (U len=1;len<=20;++len) {
            code*=2;
            for (U s=0;s<lens.size();++s) if (lens[s]==len) {
                assert(code<(1u<<len));
                U node=0;
                for (U k=len;k--;) {
                    U b=(code>>k)&1;
                    if (!tree[node].child[b]) {
                        tree[node].child[b]=U(tree.size()); tree.emplace_back();
                    }
                    node=tree[node].child[b];
                }
                auto &leaf=tree[node];
                assert(leaf.symbol==none);
                leaf.symbol=s; leaf.len=len;
                leaf.kind=s+1==lens.size()?3:(digits?min(s,2u):2u);
                ++used; ++code;
            }
        }
        assert(used==lens.size());
        prune(0,0);
        assert(!tree[0].len);
    }
};
