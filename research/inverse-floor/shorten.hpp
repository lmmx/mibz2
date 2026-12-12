#pragma once
#include "bin11.hpp"
namespace shorten{
using namespace factor;
enum Type:u{Common,Order,TooMany};
inline Type select(const Group&ordered,bool unlinked=false,bool bins=false){
    if(bins&&Bin11::fit(ordered))return Common;
    Code f;if(f.fit(ordered))return Common;
    factor::Alphabet d;d.read(ordered);
    auto payload=d.explicit_bits(d.t==2?0:f.prefix);
    auto available=d.bits()+(unlinked?0:std::bit_width(d.variants)-1);
    return payload<=available?Order:TooMany;
}
struct BlockPlan{
    u n=0,primary=0,L=0,k=0,initial=0;
    Bytes d;
    V<u> psi,spell;
    u jump(u x,u length)const{while(length--)x=psi[x];return x;}
    u to(u x)const{return jump(x,d[x]);}
    Group list(u line)const{
        Group g;
        for(u x=16*line;x<std::min(16*(line+1),n);x++)
            if(d[x])g.push({x,d[x],spell[x]});
        return g;
    }
    void load(const Phase&p,const factor::Source&base){
        n=base.n;primary=p.rank[0];L=(n+15)/16;
        assert(p.rank.size()==n);
        d.assign(n,0);psi.resize(n);spell.resize(n);
        for(u j=0;j<n;j++){
            auto x=p.rank[j];u v=0;
            for(u t=0;t<3;t++)v=(v<<8)|p.raw[(j+t)%n];
            spell[x]=v;psi[x]=p.rank[j+1<n?j+1:0];
        }
        u x=base.start,j=0;
        k=0;
        while(j<n){
            auto y=p.rank[j];
            auto&line=base.line[x>>4];u v=line.word[x&15],m=1+((v>>20)&3);
            assert((x>>4)==(y>>4)&&!d[y]);
            assert(((line.read(x&15,v)^spell[y])>>(8*(3-m)))==0);
            d[y]=m;x=v&address;j+=m;k++;
        }
        assert(j==n&&x==base.start);
        initial=k;
    }
    void insert(u x,u length){
        u old=d[x];assert(length&&length<old);
        u y=jump(x,length);assert(!d[y]);
        d[y]=old-length;d[x]=length;k++;
    }
};
struct Mutation{u x,length;};
struct Orders{
    struct Node{
        u line,begin,end,level=0;
        u need=0;
        V<u> wake;
        u number=0;
    };
    V<int> part;
    V<Node>a;V<u> q;
    u lines=0,depth=0;

    void solve(const BlockPlan&p,const V<u>&bad){
        part.assign(p.n,-1);a.clear();q.clear();lines=bad.size();depth=0;
        for(auto h:bad){
            auto g=p.list(h);g.order();factor::Alphabet d;d.read(g);
            u extra=d.bits()>=d.explicit_bits(d.t==2?0:([&](){u c;return g.common(c);})())?0:1;
            // If all bytes are in the free fields, slot order need
            // not carry a payload and can be fixed canonically.
            if(!extra)continue;
            for(u t=0;t<d.t;t++){
                u l=d.offset[t],r=d.offset[t+1];
                if(l+1==r)continue;
                for(u j=l;j<r;j++)part[g.a[j].id]=int(a.size());
                a.push_back({h,l,r,0,0,{},t});
            }
        }
        for(u m=0;m<a.size();m++){
            auto&s=a[m];auto g=p.list(s.line);g.order();
            for(u j=s.begin;j<s.end;j++){
                int y=part[p.to(g.a[j].id)];
                if(y<0)continue;
                bool repeat=false;
                for(u z=s.begin;z<j;z++)if(y==part[p.to(g.a[z].id)])repeat=true;
                if(repeat){a[y].wake.push_back(m);s.need++;}
            }
            if(!s.need)q.push_back(m);
        }
        for(u j=0;j<q.size();j++){
            auto&s=a[q[j]];depth=std::max(depth,s.level+1);
            for(u y:s.wake){
                a[y].level=std::max(a[y].level,s.level+1);
                if(!--a[y].need)q.push_back(y);
            }
        }
    }
};
struct Repair{
    bool bins=false,saving=false;
    u sweeps=0,cycles=0,one=0,two=0,prefix=0,whole=0,unpaid=0,terminal=0;
    V<u> requested,bad,stuck;
    Bytes seen;
    V<Mutation> changes;
    Orders orders;
    void change(const Group&g,const Group&r){
        for(u j=0;j<g.k;j++)if(g.a[j].d!=r.a[j].d)
            changes.push_back({g.a[j].id,r.a[j].d});
    }
    bool fix(Group g,bool independent){
        auto good=[&](Group r){r.order();return select(r,independent,bins)!=TooMany;};
        Group r=g;
        for(u j=0;j<g.k;j++){
            for(u d=g.a[j].d;--d;){
                r.a[j].d=d;
                if(good(r)){one++;change(g,r);return true;}
            }
            r.a[j]=g.a[j];
        }
        for(u j=0;j<g.k;j++)for(u a=g.a[j].d;--a;){
            r.a[j].d=a;
            for(u h=0;h<j;h++){
                for(u b=g.a[h].d;--b;){
                    r.a[h].d=b;
                    if(good(r)){two++;change(g,r);return true;}
                }
                r.a[h]=g.a[h];
            }
            r.a[j]=g.a[j];
        }
        if(saving){
            u best=17;
            Group stored;
            for(u keep=0;keep<g.k;keep++)for(u other=0;other<=keep;other++){
                for(u limit:{2,1}){
                    u cost=0;Group option=g;
                    auto same=[&](Unit v,Unit w){return v.d==w.d&&v.high(v.d)==w.high(w.d);};
                    for(u j=0;j<g.k;j++){
                        auto&x=option.a[j];
                        if(x.d<=limit||same(x,g.a[keep])||same(x,g.a[other]))continue;
                        x.d=limit;cost++;
                    }
                    if(cost&&cost<best&&good(option)){stored=option;best=cost;}
                }
            }
            if(best<=16){change(g,stored);prefix++;return true;}
        }
        u v,c=g.common(v);
        if(c){
            assert(c<=2);
            for(u j=0;j<g.k;j++)r.a[j].d=std::min(g.a[j].d,c);
            assert(good(r));change(g,r);prefix++;return true;
        }
        for(u j=0;j<g.k;j++)r.a[j].d=1;
        if(good(r)){whole++;change(g,r);return true;}
        return false;
    }
    void run(BlockPlan&p,bool capacity_only=false){
        sweeps=cycles=one=two=prefix=whole=unpaid=terminal=0;
        seen.assign(p.L,0);
        for(;;){
            sweeps++;changes.clear();requested.clear();stuck.clear();
            for(u i=0;i<p.L;i++){
                auto g=p.list(i);if(!g.k)continue;
                auto r=g;r.order();auto tag=select(r,false,bins);
                if(tag==Common)continue;
                if(tag==Order)requested.push_back(i);
                else if(!fix(g,false))stuck.push_back(i);
            }
            if(changes.empty()){
                orders.solve(p,requested);
                if(!capacity_only)for(auto&v:orders.a)if(v.need&&!seen[v.line]){
                    seen[v.line]=1;cycles++;
                    if(!fix(p.list(v.line),true))stuck.push_back(v.line);
                }
                if(changes.empty()){
                    unpaid=stuck.size();
                    terminal=orders.a.size()-orders.q.size();
                    break;
                }
                for(auto&v:orders.a)seen[v.line]=0;
            }
            for(auto m:changes)p.insert(m.x,m.length);
        }
    }
};
}
