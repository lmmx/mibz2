#pragma once
#include "erase.hpp"
namespace codeword {
// A Huffman code pruned at the first prefix that knows the length,
// run digit value or end marker, and optionally small ranks. The
// routine below never branches on or consumes the skipped bits.
struct Pruned {
    struct Node { int child[2]{},len=0,first=0; };
    vector<Node> nodes={Node{}};
    Pruned(const Tree& t,int cap){
        auto d=t.decide([&](int i){return t.lengths[i]*512+(i==t.end()?258:std::min(i,cap));});
        for(int i:t.h.syms){
            int h=0,l=t.lengths[i];
            for(int j=1;j<=d[i];++j) {
                int bit=(t.codes[i]>>(l-j))&1;
                if(!nodes[h].child[bit]){
                    nodes[h].child[bit]=int(nodes.size());
                    nodes.emplace_back();
                }
                h=nodes[h].child[bit];
            }
            nodes[h].len=l;
            nodes[h].first=t.h.base[l]+((t.codes[i]>>(l-d[i]))<<(l-d[i]))-t.h.first[l];
        }
    }
};
struct Pending{
    int pos,len,id,base;
    int rank(const Block& b) const {
        return b.trees[id].h.syms.at(base+b.prefix(pos,len))-1;
    }
};
struct Shape {
    vector<int> exact,width;
    vector<Pending> pending;
    long steps=0,over=0,read=0,knownbits=0,paidbits=0,spare=0,add=0,amb=0;
    int window,end=0;
    bool linear;
    Shape(int w,bool lin):window(w),linear(lin){}
    void acquire(const Block& b,const vector<Pruned>& p) {
        int pos=b.pos[0],target=pos;
        int place=1;
        for(int i=0;;++i){
            int id=b.which.at(i/50);
            const auto& tree=b.trees[id];const auto& t=p[id].nodes;
            if(i%50==0&&(!i||b.which[i/50-1]!=id))target=pos;
            int h=0,g=pos;
            auto launch=[&](){target=pos+window;++steps;};
            if(target<=pos)launch();
            while(!t[h].len) {
                if(g>=target&&window){
                    if(target!=pos+window)launch();
                    if(g==target)++over;
                }
                h=t[h].child[b.prefix(g++,1)];
                assert(h);
            }
            knownbits+=g-pos;
            int len=t[h].len,j=t[h].first;
            int rem=std::min(len,std::max(target,g)-pos)-(g-pos);
            if(rem)j+=b.prefix(g,rem)<<(pos+len-g-rem);
            g+=rem;
            int missing=pos+len-g;
            paidbits+=g-pos;
            int sym=tree.h.syms.at(j);
            if(missing) {
                ++amb;spare+=missing;
                int last=tree.h.syms.at(j+(1<<missing)-1);
                if(last-sym==(1<<missing)-1) {
                    ++add;
                    if(linear) {
                        sym+=b.prefix(g,missing);paidbits+=missing;
                        g+=missing;missing=0;
                    }
                }
            }
            pos+=len;
            ++read;
            if(sym==tree.end()){assert(!missing);break;}
            if(sym<2){
                assert(!missing);
                if(width.empty()){
                    width.push_back(0);exact.push_back(0);pending.push_back({0,0,0,0});
                }
                width.back()+=(sym+1)*place;place*=2;
            } else {
                width.push_back(1);place=1;
                exact.push_back(sym-1);
                pending.push_back({g,missing,id,j});
            }
        }
        end=pos;
    }
    // Finish using the residual bits. Matched names are recovered
    // afterwards solely to check all raw runs and geometry.
    std::tuple<int,int,int,int> verify(const Block& b,const Column& ref) const {
        assert(end==b.pos.back()&&read==long(b.code.size()));
        assert(long(end-b.pos[0])==paidbits+spare-unskipped());
        int n=int(width.size()),sigma=int(b.alpha.size());
        assert(n==int(ref.runs.size()));
        Erasure plan(sigma,n);
        int hits=0,bits=0,forced=0,peak=0;
        vector<int> sizes;
        for(int i=0;i<n;i++){
            if(pending[i].len==0&&exact[i]>=int(plan.recent.size()))++forced;
            if(!pending[i].len&&exact[i]<int(plan.recent.size())) {
                ++hits;bits+=width[i];
            }
            sizes.push_back(int(plan.recent.size()));
            plan.put(i,{exact[i],pending[i].len==0});
        }
        plan.close();
        auto r=exact;
        for(int i:plan.kept)if(pending[i].len){
            r[i]=pending[i].rank(b);
            if(r[i]<sizes[i])++peak;
        }
        auto out=plan.complete(r,sigma);
        assert(out==direct(r,sigma));
        vector<int> letter(n);
        int sum=0;
        for(int i=0;i<n;i++) {
            int x=out[i];
            letter[i]=x>=0?letter[x]:b.alpha.at(-1-x);
            const auto& a=ref.runs[i];
            assert(a.source==sum&&a.len==width[i]&&a.symbol==letter[i]);
            sum+=width[i];
        }
        assert(sum==ref.n);
        return {hits,bits,forced,peak};
    }
    long unskipped() const {
        if(!linear)return 0;
        long v=spare;
        for(auto p:pending)v-=p.len;
        return v;
    }
};
}
