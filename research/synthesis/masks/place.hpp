#pragma once
#include "bits.hpp"
namespace masks {
// Tree::prepare and Tree::pass_lists normally check a protected
// label and two full lists at each chord. Here there may be none.
struct Place:Tree {
    Core& s;
    Place(Core& a,Words& words):Tree(a.p,words),s(a){}
    void prepare_order(){
        // Peeling order with one parent per non-root. Include
        // edges of zero surviving mass for their old potentials.
        int n=g.order();
        struct Degree {int count=0,mask=0;};
        vector<Degree> d(n);
        parent.assign(n,-1);depth.resize(n);pass.resize(n);
        index.assign(g.size(),-1);
        for(int i=0;i<g.size();i++)if(p.state[i]==TREE)for(int j:g.e[i].at){
            ++d[j].count;d[j].mask^=i;
        }
        for(int i=0;i<n;i++)if(d[i].count<=1)queue.push_back(i);
        for(int k=0;k<n;k++){
            int i=queue[k];
            if(!d[i].count)continue;
            int a=parent[i]=d[i].mask;
            int v=g.e[a].peer(i);
            d[v].mask^=a;if(--d[v].count==1)queue.push_back(v);
        }
        assert(int(queue.size())==n);
        w.levels.resize(base+n);
        for(int k=n-1;k>=0;k--){
            int i=queue[k],a=parent[i];
            if(a<0)continue;
            int v=g.e[a].peer(i);auto& y=w.levels[base+i];
            y.up=base+v;y.label=g.e[a].label;depth[i]=depth[v]+1;
            y.h=w.levels[y.up].h+(g.e[a].at[IN]==i?1:-1)*w.len(y.label);
            b.height=std::max(b.height,depth[i]);
        }
        for(int i=0;i<g.size();i++)if(p.state[i]==EXTERIOR)index[i]=h.vertex();
    }
    void complete(){
        for(int i=0;i<g.size();i++)if(p.state[i]==EXTERIOR){
            int u=index[i];
            for(int d:{OUT,IN}){
                // A chord's outgoing incidence is an exit token.
                // Its usable width is its new incoming degree by mass.
                int k=s.out.ports[1-d].count(s.out.base[u],g.e[i].w);
                token.push_back({g.e[i].at[d],k});
            }
            extra.push_back({{},i,g.e[i].label});
        }

        for(int i:queue){
            List x[2][2];
            int missing=-1;
            for(int d:{OUT,IN}){
                int k=0;
                g.each(i,d,[&](int e){
                    if(e==parent[i]){missing=d;k=1;return;}
                    if(index[e]<0)concat(x[d][k],pass[g.e[e].peer(i)]);
                    else{
                        int t=index[e]*2+d;
                        if(token[t].rem)concat(x[d][k],{t,t});
                    }
                });
            }
            pair(i,x[IN][0],x[OUT][0],false);
            if(missing<0){
                assert(x[IN][0].empty()&&x[OUT][0].empty());continue;
            }
            if(missing==OUT)pair(i,x[IN][0],x[OUT][1],true);
            else pair(i,x[IN][1],x[OUT][0],true);
            assert(x[missing][0].empty()&&x[missing][1].empty());
            pass[i]=x[1-missing][0];
            assert(s.middle.empty()||pass[i].empty()==!s.middle[parent[i]]);
        }
        for(int i=0;i<h.order();i++){
            for(int d:{OUT,IN}){
                h.append(h.v[i].l[d],extra[i].done[d],d);
                s.out.v[i].l[d]=h.v[i].l[d];
            }
        }
        s.out.e=std::move(h.e);s.out.n=h.n;
        assert(h.n==s.b.cc&&s.out.size()+b.closed==s.b.births+s.b.deaths);
    }
    void evaluate(){prepare_order();complete();}
};
}
