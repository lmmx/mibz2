#pragma once
#include "../diagonal/test.hpp"
#include "value.hpp"
#include <iostream>

namespace reach {
using diag::Bytes;
using diag::Dense;

// k-prefix class at each F row. Advance one letter by extending to
// the left. In F order, adjacent equal first letters see their tails
// in order. No primary is involved.
struct Levels {
    const Dense& d;
    int n, k = 1;
    vector<int> pre, gram;
    explicit Levels(const Dense& d):d(d),n(d.f.size()),pre(n),gram(n) {
        for (int i=1;i<n;++i) gram[i]=gram[i-1]+(d.f[i]!=d.f[i-1]);
    }
    void advance() {
        std::swap(pre, gram);
        for (int i=1;i<n;++i)
            gram[i]=gram[i-1]+(d.f[i]!=d.f[i-1] || pre[d.psi[i]]!=pre[d.psi[i-1]]);
        ++k;
    }
};
struct Atlas {
    int k, gram_count, heads=0, cuts=0, bets=0, kept=0;
    vector<int> origin, link;
    Bytes bank;
    struct Join {
        int x, y, w;
        bool operator<(const Join& o) const {
            if (w!=o.w) return w>o.w;
            if (x!=o.x) return x<o.x;
            return y<o.y;
        }
    };
    // Each positive transition weight is exactly the size of an
    // interval at level k+1. Break ties by rank, not by text order.
    explicit Atlas(const Levels& a):k(a.k),gram_count(a.gram.back()+1),
        origin(gram_count,-1),link(gram_count,-1) {
        int v=a.pre.back()+1;
        const auto& p=a.d.psi;
        const auto& g=a.gram;
        vector<int> row(gram_count),pred(gram_count,-1);
        vector<Join> list;
        for(int i=0;i<a.n;) {
            int x=g[i],y=g[p[i]],j=i+1;
            row[x]=i;
            while(j<a.n && g[j]==x && g[p[j]]==y) ++j;
            list.push_back({x,y,j-i});
            i=j;
        }
        bets=int(list.size());
        std::sort(list.begin(),list.end());
        for(auto [x,y,w]:list) if(link[x]<0 && pred[y]<0) {
            link[x]=y;pred[y]=x;kept+=w;
        }
        vector<int> available(v,-1),chain(gram_count,-1);
        for(int y=gram_count-1;y>=0;--y) if(pred[y]<0) {
            int m=a.pre[row[y]];
            chain[y]=available[m];available[m]=y;
        }
        for(int x=0;x<gram_count;++x) if(link[x]<0) {
            int m=a.pre[p[row[x]]],y=available[m];
            if(y>=0) {
                link[x]=y;pred[y]=x;available[m]=chain[y];
            }
        }
        // Append each connected path only once, cutting each cycle
        // at its lowest-index edge. Track observed weight after cuts.
        auto emit=[&](int i){
            for(;;) {
                assert(origin[i]<0);
                origin[i]=int(bank.size());
                int j=row[i];
                bank.push_back(a.d.f[j]);
                int next=link[i];
                if(next<0 || origin[next]>=0) {
                    if(next>=0) {
                        assert(pred[next]==i);
                        link[i]=-1;++cuts;
                    }
                    for(int t=1;t<k;++t) {
                        j=p[j];bank.push_back(a.d.f[j]);
                    }
                    break;
                }
                i=next;
            }
        };
        for(int y=0;y<gram_count;++y) if(pred[y]<0) {emit(y);++heads;}
        for(int y=0;y<gram_count;++y) if(origin[y]<0) emit(y);
        assert(int(bank.size())==gram_count+(heads+cuts)*(k-1));
    }
};
struct Lap {
    int n, k;
    const Levels& a;
    const Atlas& t;
    vector<int> marks, origin;
    Bytes word;
    Lap(int x,const Levels& a,const Atlas& t):
        n(a.n),k(a.k),a(a),t(t),origin(n),word(n) {
        for(int i=0;i<n;++i) {
            int j=a.d.psi[x], g=a.gram[x];
            origin[i]=t.origin[g];
            word[i]=a.d.f[x];
            if(t.link[g]!=a.gram[j]) marks.push_back(i);
            x=j;
        }
    }
    int unpacked() const {
        int bad=0;
        for(int i=0;i<n;++i)
            for(int h=0;h<k && i+h<n;++h) bad+=t.bank[origin[i]+h]!=word[(i+h)%n];
        return bad;
    }
};
} // namespace reach
