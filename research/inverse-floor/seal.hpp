#pragma once
#include "intervalcount.hpp"
#include "joinwords.hpp"
namespace sealed {
using namespace trialcount;
struct Diagonal{
    struct Span{u a,b,count;};
    struct Bucket{
        V<Span> rows;
        u pos=0,n=0,first=0,base=0,min=0;
        void clear(){rows.clear();pos=n=first=base=min=0;}
        // occ(letter, C + k). k in [0,n] of the same F bucket.
        u at(u k)const{
            assert(k<=n);
            if(rows.empty()||k<=rows.front().a)return base;
            auto it=std::lower_bound(rows.begin(),rows.end(),k,[](const Span&r,u v){return r.a<v;});
            auto r=it[-1];
            return r.count+std::min(k,r.b)-r.a;
        }
        u more(u v)const{return at(at(at(v)));}
    };
    std::array<Bucket,256> id;
    V<u> live;
    u count=0,stored=0,requested=0,cells=0;
    // Same shifts and end bitmaps as Index::set. During the second
    // pass only the current letter bucket can receive another range.
    void make(const V<layers::Input>&v,Index&idx){
        for(auto&g:id)g.clear();
        count=stored=requested=cells=0;live.clear();
        for(auto r:v)id[r.letter].n+=r.length;
        idx.n=0;for(auto&g:id){g.first=idx.n;idx.n+=g.n;}
        assert(idx.n<=900000&&idx.n);
        idx.tab.clear();idx.tab.reserve(v.size());
        idx.dir.assign((idx.n+63)/64,{});
        u x=0;
        for(auto [w,c]:v){
            auto&g=id[c];u end=x+w,y=g.first;
            idx.tab.push_back({end+(c<<24),y+g.pos-x});
            idx.dir[(end-1)>>6].endings|=wide(1)<<((end-1)&63);
            if(x<y)g.base=g.pos+std::min(w,y-x);
            u lo=std::max(y,x),hi=std::min(y+g.n,end);
            if(lo<hi){
                g.rows.push_back({lo-y,hi-y,g.pos+lo-x});
                stored++;cells+=hi-lo;
            }
            x=end;g.pos+=w;
        }
        u num=0;for(auto&r:idx.dir){r.count=num;num+=std::popcount(r.endings);}
        assert(num==idx.tab.size());
        for(u c=0;c<id.size();c++){
            auto&g=id[c];if(!g.n)continue;
            g.min=g.more(0);auto m=g.more(g.n)-g.min;
            if(m){count+=m;live.push_back(c);}
        }
    }
    u prefix(const std::array<u,256>&hits)const{
        u s=0;for(u c:live){auto&g=id[c];s+=g.more(hits[c])-g.min;}
        return s;
    }
    bool certify(const V<layers::Input>&runs,u n,u a,Cover&z){
        if(n==1){z={{0,1},{1,1}};return count==1;}
        if(!count){z={};return true;}
        auto lo=id[10].first,hi=id[11].first,end=id[32].first;
        if(lo+end-hi>count||end<count)return false;
        u p=count-(end-hi);if(hi==end)end=hi=p;
        z={{0,p},{hi,end}};
        if(!z.valid(a))return false;
        std::array<u,256> occ{};
        u x=0,i=0;
        auto calc=[&](u y){
            assert(x<=y&&y<=n);
            while(x<y){
                auto r=runs[i];
                if(x+r.length>y){
                    occ[r.letter]+=y-x;
                    auto q=prefix(occ);
                    occ[r.letter]-=y-x;
                    requested++;return q;
                }
                occ[r.letter]+=r.length;
                x+=r.length;i++;requested++;
            }
            return prefix(occ);
        };
        if(calc(p)!=p)return false;
        return hi==end||(calc(hi)==p&&calc(end)==count);
    }
    u capacity()const{
        u z=sizeof(*this)+live.capacity()*4;
        for(auto&g:id)z+=g.rows.capacity()*sizeof(Span);
        return z;
    }
};
struct Certifier{
    Diagonal d;
    Build maker;
    Route out;
    Cover cut;
    fitted::Linked final;
    fitted::Construction join;
    wide init=0,cert=0,order=0,resid=0,finish=0;
    void run(const V<layers::Input>&r,u p){
        auto t=Clock::now();d.make(r,maker.idx);
        maker.init(p,out);init=ticks(t);
        t=Clock::now();assert(d.certify(r,maker.n,maker.a,cut));cert=ticks(t);
        t=Clock::now();
        while(!maker.tasks.empty()){
            auto g=maker.tasks.back();maker.tasks.pop_back();maker.group(g,8,out);
        }
        order=ticks(t);
        t=Clock::now();maker.residual(r,out);resid=ticks(t);
        t=Clock::now();join.project(out,maker.a,final);finish=ticks(t);
    }
};
}
