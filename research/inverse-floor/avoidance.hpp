#pragma once
#include "aperture.hpp"
namespace avoidance {
using namespace aperture;
struct Widths {
    V<u> budget;
    // At h=1 all unvisited descendants have width one.
    void start(u n,u){budget.assign(n,1);}
    void input(Range g){
        u cap=g.lo?g.w:~0u;
        std::fill_n(budget.begin()+g.lo,g.w,cap);
    }
    void piece(Range,u,u,u,u){}
    void early(Range){}
    void halt(Range g){assert(g.w==1);budget[g.lo]=1;}
};
struct Images {
    V<layers::Input> runs;
    Index idx;
    u n=0,a=0;
    V<Range> image,ranks;
    u cuts=0;
    void reset(const V<layers::Input>&r,u limit,bool split){
        a=limit;runs.clear();n=0;cuts=0;
        for(auto e:r){
            if(split&&n<a&&n+e.length>a){
                runs.push_back({a-n,e.letter});runs.push_back({n+e.length-a,e.letter});cuts++;
            }else runs.push_back(e);
            n+=e.length;
        }
        idx.set(runs);u x=0;
        image.resize(runs.size());ranks.resize(runs.size());
        for(u j=0;j<runs.size();j++){
            u y=x+idx.tab[j].add;
            ranks[j]={x,runs[j].length};
            x+=runs[j].length;
            image[j]={y,runs[j].length};
        }
    }
    template<class T>void others(u j,T act)const{
        auto g=image[j];
        auto x=std::max(g.lo,a),hi=g.end();
        if(x>=hi)return;
        for(u k=idx.locate(x);k<ranks.size()&&ranks[k].lo<hi;k++)act(k);
    }
    void check(const Lap&l)const{
        for(u j=0;j<runs.size();j++){
            auto g=image[j];u count=0;
            others(j,[&](u k){
                auto x=std::max(a,std::max(g.lo,ranks[k].lo));
                auto hi=std::min(g.end(),ranks[k].end());
                assert(x<hi);
                for(u z=x;z<hi;z++){
                    assert(l.psi[z]==z-g.lo+ranks[j].lo);
                    count++;
                }
            });
            assert(count+std::min(g.end(),std::max(g.lo,a))-g.lo==g.w);
        }
    }
};
struct Solution{
    V<u> limit;
    V<u> todo;
    struct Count{
        u initial=0,kept=0,first=0,partial=0,firstcuts=0,lastcuts=0,full=0,runs=0,adj=0;
        bool strict=true,weak=true;
    };
    Bytes seed,off;
    Count solve(const Images&g,const Widths&w,const Lap&l,u h){
        Count c;limit.resize(g.runs.size());
        seed.resize(g.n);todo.clear();
        for(u j=0;j<g.runs.size();j++){
            auto p=g.ranks[j];u n=0;
            for(u x=p.lo;x<p.end();x++){
                bool live=w.budget[x]>h;n+=live;
                if(x!=p.lo)c.firstcuts+=live!=(w.budget[x-1]>h);
                assert(!live||x<g.a||w.budget[l.psi[x]]>h);
            }
            if(n&&n!=p.w)c.partial++;
            c.initial+=n;
            bool take=n==p.w;
            if(!take)todo.push_back(j);else c.first+=p.w;
            limit[j]=take;
            std::fill_n(seed.begin()+p.lo,p.w,b(!take));
        }
        // Weak closure. Only original conflicts bind the other members
        // of a run, thereafter individual exclusions suffice.
        off=seed;
        // Enumerate all predecessors by reverse paths from the roots.
        for(u j=0;j<g.a;j++){
            u x=j;bool closed=off[x];
            for(;;){
                x+=g.idx.tab[g.idx.locate(x)].add;
                if(x<g.a)break;
                closed=closed||off[x];off[x]=closed;
            }
        }
        for(u x=0;x<g.n;x++){
            if(x<g.a)c.weak&=!off[x];
            else assert(off[x]||!off[l.psi[x]]);
            c.kept+=!off[x];
            if(x&&off[x]!=off[x-1]&&g.idx.locate(x)==g.idx.locate(x-1))c.lastcuts++;
        }
        // Exact closure. The worklist contains precisely the run
        // vertices excluded so far. Visit each such vertex once.
        for(u i=0;i<todo.size();i++){
            g.others(todo[i],[&](u k){
                c.adj++;
                if(limit[k]){limit[k]=0;todo.push_back(k);}
            });
        }
        for(u j=0;j<g.ranks.size();j++){
            auto p=g.ranks[j];
            if(!limit[j]){
                if(p.lo<g.a)c.strict=false;
                continue;
            }
            c.runs++;c.full+=p.w;
            for(u x=p.lo;x<p.end();x++){
                assert(!off[x]&&(x<g.a||limit[g.idx.locate(l.psi[x])]));
            }
        }
        assert(c.full<=c.kept&&c.kept<=c.first&&c.first<=c.initial);
        return c;
    }
};
}
