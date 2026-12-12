#pragma once
#include "transfer.hpp"
namespace own {
struct Assignment{u to,n;};
struct Copy{u to,from,n;};
struct Flat{
    V<byte_t> bytes;
    V<Assignment> data;
    V<Copy> copy;
    u size=0,stars=0,visits=0,shorts=0,repeats=0,links=0;
    uint64_t copied=0;
    explicit Flat(u n):size(n){}
    u add(u x,u y)const{assert(x<size&&y<=size);return x+y>=size?x+y-size:x+y;}
    void put(u dest,const byte_t*x,u w){
        if(!w)return;
        bytes.insert(bytes.end(),x,x+w);
        data.push_back({dest,w});
    }
    void defer(u a,u b,u w){copy.push_back({a,b,w});copied+=w;}
    template<size_t W>bool layout(const Seed&base,const Net&g,Pin p,const V<Word<W>>&heads,const V<Level>&layers){
        // The top permutation alone is materialized.
        struct Edge{u q,next;};
        V<Edge> table;table.reserve(g.mass);
        V<u>cursor;
        for(auto&e:g.a)cursor.push_back(e.slot);
        for(auto x:g.r)for(u j=0;j<x.width;++j)table.push_back({x.id,cursor[x.id]++});
        assert(table.size()==g.mass);
        V<u> address(g.a.size(),none);
        u start=g.v[p.at].base+p.pos,pos=start;
        u end=(size-p.shift%size)%size;
        uint64_t total=0;
        for(u i=0;i<g.mass;++i){
            if(i&&pos==start)return false;
            auto [q,next]=table[pos];pos=next;
            u w=g.a[q].len;
            assert(w<=size);total+=w;++visits;
            end=add(end,size-w);
            if(w<=W){
                if(w)put(end,heads[q].data()+W-w,w);
                ++shorts;
            }else if(address[q]==none){address[q]=end;++stars;}
            else {defer(end,address[q],w);++repeats;}
        }
        if(pos!=start||total!=size)return false;
        for(auto it=layers.rbegin();it!=layers.rend();++it){
            auto&h=*it;
            V<u> child(h.old,none);
            for(auto a:h.pass){
                assert(address[a.parent]!=none&&child[a.child]==none);
                child[a.child]=add(address[a.parent],a.at);++links;
            }
            u src=0;
            for(auto a:h.put){
                assert(address[a.parent]!=none);
                put(add(address[a.parent],a.at),h.bytes.data()+src,a.n);src+=a.n;
            }
            assert(src==h.bytes.size());
            for(auto a:h.copy){
                assert(address[a.loser]!=none&&address[a.winner]!=none);
                defer(address[a.loser],add(address[a.winner],a.at),a.n);
            }
            address=std::move(child);
        }
        for(u q=0;q<address.size();++q){
            auto e=base.g.a[q];
            if(e.len<=W){assert(address[q]==none);continue;}
            assert(address[q]!=none);put(address[q],base.data.data()+e.old,e.len);
        }
        assert(bytes.size()+copied==size);
        return true;
    }
    template<bool Check>void fill(V<byte_t>&out)const{
        out.resize(size);
        V<byte_t> filled;
        if constexpr(Check)filled.resize(size);
        u src=0;
        for(auto [to,n]:data){
            if constexpr(Check)for(u j=0;j<n;++j){auto&x=filled[add(to,j)];assert(!x);x=1;}
            u a=std::min(n,size-to);
            std::memcpy(out.data()+to,bytes.data()+src,a);
            if(n>a)std::memcpy(out.data(),bytes.data()+src+a,n-a);
            src+=n;
        }
        for(auto it=copy.rbegin();it!=copy.rend();++it){
            auto [to,from,n]=*it;
            if constexpr(Check){
                for(u j=0;j<n;++j)assert(filled[add(from,j)]);
                for(u j=0;j<n;++j){auto&x=filled[add(to,j)];assert(!x);x=1;}
            }
            while(n){
                u a=std::min(n,size-std::max(to,from));
                std::memcpy(out.data()+to,out.data()+from,a);
                n-=a;to=add(to,a);from=add(from,a);
            }
        }
        if constexpr(Check)for(auto x:filled)assert(x);
    }
};
}
