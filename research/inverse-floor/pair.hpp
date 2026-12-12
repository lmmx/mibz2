#pragma once
#include "signature.hpp"
namespace paired{
using namespace signature;
struct Machine{
    BlockPlan p;
    Square sq;
    V<u> slot,flipped;
    V<wide> attempts;
    u first_unknown=0,operations=0,rounds=0,trials=0,again=0,active=0;
    wide space=0;
    void select(const Bytes&l,u primary,const Bytes&mask){
        u n=p.n=l.size();p.primary=primary;p.L=(n+15)/16;
        assert(0<n&&n<=900000&&mask.size()==(n+7)/8);
        std::array<u,256> base{};
        for(b x:l)base[x]++;
        std::exclusive_scan(base.begin(),base.end(),base.begin(),0u);
        p.psi.resize(n);
        for(u x=0;x<n;x++)p.psi[base[l[x]]++]=x;
        auto yes=[&](u a){return (mask[a/8]>>(a&7))&1;};
        assert(primary<n&&yes(primary));
        p.d.assign(n,0);p.spell.resize(n);p.k=0;
        for(u x=0;x<n;x++)if(yes(x)){
            u y=x,v=0;
            for(u j=1;j<=3;j++){
                y=p.psi[y];v=(v<<8)|l[y];
                if(yes(y)&&!p.d[x])p.d[x]=j;
            }
            assert(p.d[x]);p.spell[x]=v;p.k++;
        }
    }
    u jump(u x)const{return p.to(p.to(x));}
    bool solve(){
        auto&s=sq;if(s.deferred.empty())return true;
        assert(s.size<=2000000);
        // Follow the finite relative order map. Only a witness can
        // settle success; an orbit without one does not settle failure.
        wide v=0;attempts.clear();
        for(u step=0;step<64;step++){
            if(std::find(attempts.begin(),attempts.end(),v)!=attempts.end())break;
            attempts.push_back(v);rounds++;
            if(s.trial(v))return true;
            v=s.signature();assert(v<s.size);
        }
        for(v=0;v<s.size;v++){
            trials++;
            if(s.trial(v))return true;
        }
        return false;
    }
    void arrange(Slot*table){
        auto&s=sq;auto n=p.n;
        s.owner.assign(n,-1);s.id.resize(n);s.to.resize(n);
        std::iota(s.id.begin(),s.id.end(),0u);
        s.fields.clear();s.groups.clear();
        slot.assign(n,~0u);active=0;
        for(u h=0;h<p.L;h++){
            auto g=p.list(h);
            auto&t=table[h];t={};
            if(!g.k)continue;
            active++;g.order();
            Code code;
            if(code.fit(g))code.store(g,t);
            else if(Bin11::fit(g))Bin11::write(g,t);
            else{
                bool flip=std::find(flipped.begin(),flipped.end(),h)!=flipped.end();
                if(flip)std::reverse(g.a,g.a+g.k);
                reorder::Hidden f;
                auto key=f.write(g,t,flip);
                u cost=f.explicit_bits(f.prefix);
                if(cost>f.bits()){
                    auto ix=u(s.fields.size());
                    s.fields.push_back({h,cost-f.bits(),key,f.variants,{}});
                    for(u j=0;j<f.t;j++){
                        auto l=f.offset[j],r=f.offset[j+1];
                        if(r==l+1)continue;
                        auto pos=u(s.groups.size());
                        s.fields.back().pieces.push_back(pos);
                        s.groups.push_back({h,16*h+l,r-l,ix,0,false,{},0});
                        for(u k=l;k<r;k++)s.owner[h*16+k]=int(pos);
                    }
                    s.put(ix,key);
                }
            }
            for(u j=0;j<g.k;j++)slot[g.a[j].id]=16*h+j;
        }
        for(u x=0;x<n;x++)if(p.d[x])s.to[slot[x]]=slot[jump(x)];
        s.connect();
    }
    u id(u x)const{
        assert(x<p.n&&p.d[x]&&slot[x]<p.n);
        return sq.id[slot[x]];
    }
    void pack(Slot*table){
        auto&s=sq;
        rounds=trials=again=operations=0;flipped.clear();
        arrange(table);first_unknown=s.deferred.size();space=s.size;
        if(!solve()){
            // Generic second representation: exchange the two complete
            // length-three spelling ranges of pending fields.
            for(u field:s.open){
                auto h=s.fields[field].line;
                auto g=p.list(h);g.order();
                factor::Alphabet d;d.read(g);
                if(d.t==2&&d.num[3]==2)flipped.push_back(h);
            }
            assert(!flipped.empty());
            again++;
            arrange(table);assert(solve());
        }
        for(u x=0;x<p.n;x++)if(p.d[x]){
            u at=id(x),target=id(jump(x));
            assert(at/16==x/16&&target<p.n);
            auto&v=table[at>>4].a[at&15];assert(!(v&0x3fffffff));
            v|=target;operations++;
        }
        assert(operations==p.k);
    }
    void verify(const Slot*table)const{
        for(auto&g:sq.groups){
            auto j=g.start&15;
            auto&line=table[g.h];
            reorder::Hidden f;f.unpack(line.header(),line,g.h,sq.observation);
            assert(f.pathrank(line,j,j+g.width,g.h,sq.observation)==g.digit);
        }
        Bytes visited(p.n,0);
        for(u x=0;x<p.n;x++)if(p.d[x]){
            auto a=id(x);assert(!visited[a]);visited[a]=1;
            auto s=decode(table[a>>4],a&15,a>>4,sq.observation);
            assert(s.d==p.d[x]&&s.high(s.d)==p.spell[x]>>(8*(3-s.d)));
            assert((table[a>>4].a[a&15]&0x3fffffff)==id(jump(x)));
        }
    }
};
}
