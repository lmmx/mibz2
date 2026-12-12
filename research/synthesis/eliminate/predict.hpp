#pragma once
#include "join.hpp"
namespace eliminate{
// A repeated top in the decreasing stack represents equal boundary
// values with only smaller values in between.
struct Prior{
    VI stack;
    enum class Answer{same,maximum,internal};
    Answer take(int x){
        while(!stack.empty()&&stack.back()<x)stack.pop_back();
        if(!stack.empty()&&stack.back()==x)return Answer::same;
        bool high=stack.empty();stack.push_back(x);
        return high?Answer::maximum:Answer::internal;
    }
};
struct Projection{
    VI step,vertex;
    Bytes under,in,wall;
    Projection(const GraphInput&a,const Graph&g,const Bytes&forced):
        step(g.n),vertex(g.n),under(g.n),in(g.n),wall(g.n){
        for(int i=0;i<g.r;i++){
            auto u=a.e[i];
            for(int j=0;j<u.w;j++){
                vertex[u.l+j]=i;
                step[u.l+j]=u.f+j;
                under[u.l+j]=j>0;
                in[u.f+j]=j>0;
            }
        }
        int rank=0;
        for(int k=0;k<int(g.arcs.size());k++){
            auto e=g.arcs[k];
            if(forced[k])std::fill_n(wall.begin()+rank,e.len,1);
            rank+=e.len;
        }
        assert(rank==g.n&&wall[a.p]);
    }
};
struct Prediction{
    int hits=0,both=0,split=0,chains=0,rings=0,aperture=0;
    int contacts=0,extra=0,cyclic=0;
    Projection const&v;
    const Graph&g;
    VI rank;
    Prediction(const Projection&p,const Graph&graph,const VI&order):v(p),g(graph),rank(ranks(order)){}
    void gap(){
        Bytes flags(g.n);
        VI path;Prior s;
        auto walk=[&](int i){
            path.clear();chains++;
            do{
                assert(v.under[i]&&!flags[i]);flags[i]=4;path.push_back(i);
                i=v.step[i];
            }while(v.under[i]);
            for(int dir:{1,2}){
                s.stack.clear();
                int n=path.size();
                for(int k=0;k<n;k++){
                    int j=dir==1?k:n-1-k;
                    auto x=path[j];
                    if(k&&v.wall[dir==1?x:path[j+1]])break;
                    auto t=s.take(rank[v.vertex[x]]);
                    if(t==Prior::Answer::same)break;
                    if(t==Prior::Answer::maximum)flags[x]|=dir;
                }
            }
            int common=0;
            for(int x:path){
                hits+=bool(flags[x]&3);common+=(flags[x]&3)==3;
            }
            assert(common<=1);
            both+=common;split+=!common;
        };
        for(int j=0;j<g.n;j++)if(v.under[j]&&!v.in[j])walk(j);
        for(int j=0;j<g.n;j++)if(v.under[j]&&!flags[j]){
            int x=j;
            do{assert(!flags[x]&&v.under[x]);flags[x]=4;x=v.step[x];}while(x!=j);
            rings++;
        }
        assert(chains==int(g.arcs.size())-g.r);
    }
    // On each marked linear section count minimal repeated maxima.
    // On an unmarked cycle at least one self-return must occur. Start
    // just after an innermost one, found by scanning from a maximum.
    void row(){
        Bytes seen(g.n);
        Prior s;
        for(int v0=0;v0<g.n;v0++){
            if(seen[v0])continue;
            int x=v0,start=-1,high=v0;
            do{
                seen[x]=1;
                if(v.wall[x])start=x;
                if(rank[v.vertex[high]]<rank[v.vertex[x]])high=x;
                x=v.step[x];
            }while(x!=v0);
            if(start<0){
                cyclic++;x=high;s.stack.clear();
                for(int j=0;j<=g.n;j++){
                    if(s.take(rank[v.vertex[x]])==Prior::Answer::same){start=x;break;}
                    x=v.step[x];
                }
                assert(start>=0);
            }
            s.stack.clear();
            x=start;
            do{
                if(v.wall[x]){s.stack.clear();contacts++;}
                int k=rank[v.vertex[x]];
                if(s.take(k)==Prior::Answer::same){
                    extra++;s.stack.clear();s.take(k);
                }
                x=v.step[x];
            }while(x!=start);
            if(!v.wall[start]){
                assert(s.take(rank[v.vertex[start]])==Prior::Answer::same);
                extra++;
            }
        }
    }
    void check(const Cost&z)const{
        assert(g.r+hits==z.splices&&g.r+both==z.ties);
        assert(int(g.arcs.size())+z.openings-z.ties==z.words);
        assert(z.openings+split==z.words);
        assert(z.visits==extra+contacts&&z.self==extra);
    }
};
}// namespace eliminate
