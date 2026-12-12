#pragma once
#include "base.hpp"
namespace own {
// Private placements, literal groups and copy slices (in loss order).
struct Pass{u child,parent,at;};
struct Place{u parent,at,n;};
struct Share{u loser,winner,at,n;};
struct Level{
    V<Pass> pass;
    V<Place> put;
    V<byte_t> bytes;
    V<Share> copy;
    u old=0,vertices=0,roots=0,losses=0,shorts=0,private_short=0,small_loss=0,maxgroup=0;
    uint64_t grouped=0,registers=0;
    size_t size()const{return pass.size()*sizeof(Pass)+put.size()*sizeof(Place)+copy.size()*sizeof(Share)+bytes.size();}
};
template<size_t W>using Word=std::array<byte_t,W>;
template<size_t W>V<Word<W>> prefixes(const Seed&s){
    V<Word<W>> a;
    if constexpr(W){
        a.resize(s.g.a.size());
        for(u j=0;j<a.size();++j){
            auto e=s.g.a[j];u w=std::min<u>(e.len,W);
            std::copy_n(s.data.begin()+e.old+e.len-w,w,a[j].end()-w);
        }
    }
    return a;
}
// Occurrence words are stored forward. The LF trajectory extends on
// the left. Only the rightmost W positions of a register are used.
template<size_t W>
Level assign(const Net&g,const Lift&l,const Stops&s,V<Word<W>>&in){
    Level h;
    const u n=g.a.size(),m=s.h.a.size();h.old=n;h.vertices=m;
    assert(n==s.g.v.size()&&s.post.size()==n);
    V<u> restored(s.h.v.size()),at(n),rank(n);
    for(u i=0;i<n;++i){
        if(s.index[i]!=none)restored[s.index[i]]=i;
        rank[s.post[i]]=i;at[l.site[i]]=i;
    }
    auto start=[&](u q){return s.g.a[s.h.a[q].old].to;};
    auto parent=[&](u v){return s.def[v]==none?none:s.g.a[s.def[v]].to;};
    auto stop=[&](u q){return restored[s.h.a[q].to];};
    auto level=[&](u q){return s.depth[stop(q)];};
    auto len=[&](u q){return s.h.a[q].len;};
    V<Word<W>> tape;
    if constexpr(W){
        tape.resize(n);h.registers=uint64_t(n+m)*W;
        for(auto it=s.post.rbegin();it!=s.post.rend();++it){
            u v=*it,old=at[v],q=parent(v);
            auto&x=tape[v];u k=std::min<u>(g.a[old].len,W);
            if(k<W&&q!=none)std::copy_n(tape[q].begin()+k,W-k,x.begin());
            std::copy_n(in[old].end()-k,k,x.end()-k);
        }
        in.resize(m);
        for(u q=0;q<m;++q)in[q]=tape[start(q)];
    }
    V<u> best(n,none);
    auto offer=[&](u v,u q){
        u &w=best[v];
        if(w==none||rank[stop(w)]<rank[stop(q)]||(stop(w)==stop(q)&&w>q))w=q;
    };
    for(u q=0;q<m;++q){
        u v=start(q);
        assert(len(q)==g.a[at[v]].len+s.depth[v]-level(q));
        h.shorts+=len(q)<=W;
        offer(v,q);
    }
    for(u v:s.post){
        assert(best[v]!=none);
        if(u p=parent(v);p!=none)offer(p,best[v]);
        else ++h.roots;
    }
    struct Pending{u v,offset,w,num;};
    V<Pending> buffer;
    if constexpr(W)buffer.resize(m);
    auto flush=[&](u q){
        if constexpr(W){
            auto&b=buffer[q];if(!b.w)return;
            auto&x=tape[b.v];
            h.put.push_back({q,b.offset,b.w});
            h.bytes.insert(h.bytes.end(),x.end()-b.w,x.end());
            h.maxgroup=std::max(h.maxgroup,b.num);h.grouped+=b.num;
            b.w=0;
        }
    };
    auto small=[&](u q,u v,u off,u w){
        if(!w)return;
        if constexpr(W){
            auto&b=buffer[q];assert(w<=W);
            if(b.w&&b.w+w>W)flush(q);
            if(!b.w)b={v,off,w,1};
            else {assert(b.offset==off+w);b.offset=off;b.w+=w;++b.num;}
        }else assert(false);
    };
    auto lose=[&](u q,u v){
        ++h.losses;
        if(len(q)<=W)return;
        u winner=best[v];
        assert(level(winner)<=level(q)&&q!=winner);
        u w=g.a[at[v]].len+s.depth[v]-level(q);
        assert(w<=len(q));
        if(w<=W){
            ++h.small_loss;small(q,v,0,w);
        }else{
            u pos=level(q)-level(winner);
            assert(w+pos<=len(winner));h.copy.push_back({q,winner,pos,w});
        }
        flush(q);
    };
    for(u q=0;q<m;++q)if(u v=start(q);best[v]!=q)lose(q,v);
    for(u v:s.post){
        u q=best[v],id=at[v],w=g.a[id].len;
        if(len(q)>W){
            u off=s.depth[v]-level(q);
            assert(w+off<=len(q));
            if(w<=W){++h.private_short;small(q,v,off,w);}
            else {flush(q);h.pass.push_back({id,q,off});}
        }else assert(w<=W);
        if(u p=parent(v);p==none)flush(q);
        else if(best[p]!=q)lose(q,p);
    }
    assert(h.losses+h.roots==m);
    return h;
}
}
