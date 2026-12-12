#pragma once
#include "path.hpp"
namespace chords {
struct Lift { List list; };
struct Span {int arc,begin,w;};
struct Route {int x,y,w,q,begin,end;};
// Eliminate the one extra vertex per unicyclic component.
// The new ordered lists of each real vertex are obtained by
// replacing each old incidence by its own list in local order.
struct Resolve {
    const Tree& t;
    const Net& g;
    Words& w;
    Bill& b;
    Net out;
    vector<List> replace;
    vector<Span> port[2];
    vector<int> touched;
    explicit Resolve(const Tree& stage):t(stage),g(t.h),w(t.w),b(t.p.b){}
    void link(int old,int e,int s){out.append(replace[old],{e,e},s);}
    bool reduce(int v){
        int start[2]={-1,-1};
        int loop=-1,delta=0;
        for(int s:{OUT,IN}){
            int pos=0;
            port[s].clear();
            g.each(v,s,[&](int i){
                auto e=g.e[i];
                if(e.peer(v)==v){
                    assert(start[s]<0);loop=i;start[s]=pos;
                }else{
                    assert(e.peer(v)<b.keep);
                    port[s].push_back({i,pos,e.w});
                    pos+=e.w;
                }
            });
            if(!s)delta=pos;else assert(pos==delta);
        }
        if(!delta)return false;
        Route routes[4];int count=0;
        auto put=[&](int x,int y,int k,int q){
            if(k)routes[count++]={x,y,k,q,0,0};
        };
        int code=0;
        if(loop<0){
            ++b.no_loop;put(0,0,delta,0);
        }else{
            int d=std::abs(start[OUT]-start[IN]);
            if(!d)return false;
            ++b.loops;
            int k=g.e[loop].w;code=g.e[loop].label;
            int l=std::min(start[OUT],start[IN]),r=k%d,q=k/d;
            assert(l+d<=delta);
            put(0,0,l,0);
            if(start[IN]>start[OUT]){
                ++b.cw;put(l,l+d-r,r,q+1);put(l+r,l,d-r,q);
            }else{
                ++b.ccw;put(l,l+r,d-r,q);put(l+d-r,l,r,q+1);
            }
            put(l+d,l+d,delta-l-d,0);
            b.turn=std::max(b.turn,q+int(r!=0));b.folded+=k;
        }
        touched.clear();int base=out.size();
        for(int s=0;s<count;s++){
            auto& h=routes[s];
            int i=0,j=0;
            auto& a=port[IN];auto& c=port[OUT];
            h.begin=out.size();
            for(int k=0;k<h.w;){
                int x=h.x+k,y=h.y+k;
                while(a[i].begin+a[i].w<=x)++i;
                while(c[j].begin+c[j].w<=y)++j;
                auto u=a[i],z=c[j];
                int m=std::min({h.w-k,u.w+u.begin-x,z.w+z.begin-y});
                assert(m>0);
                auto e=g.e[u.arc],f=g.e[z.arc];
                int value=w.join(e.label,code,h.q,f.label);
                int id=out.add(e.at[OUT],f.at[IN],m,value);
                link(u.arc,id,OUT);touched.push_back(z.arc);
                ++b.pieces;b.powers+=h.q>0;
                k+=m;
            }
            h.end=out.size();
        }
        // At most four pieces of the circle, replay the same
        // generated arcs in the order at the other side.
        for(int y=0;y<delta;){
            int j=0;while(j<count&&routes[j].y!=y)++j;assert(j<count);
            auto h=routes[j];
            for(int i=h.begin;i<h.end;i++)link(touched[i-base],i,IN);
            y+=h.w;
        }
        int removed=port[IN].size()+port[OUT].size()+(loop>=0);
        assert(out.size()-base<=removed-1);(void)removed;
        return true;
    }
    bool run(){
        int k=b.keep;
        out.v.resize(k);replace.resize(g.size());
        for(int i=k;i<g.order();i++)if(!reduce(i))return false;
        for(int i=0;i<g.size();i++){
            auto x=g.e[i];
            if(x.at[0]<k&&x.at[1]<k){
                int j=out.add(x.at[0],x.at[1],x.w,x.label);
                replace[i]={j,j};
            }
        }
        for(int i=0;i<k;i++){
            for(int s:{OUT,IN})g.each(i,s,[&](int j){
                assert(!replace[j].empty());out.append(out.v[i].l[s],replace[j],s);
            });
            assert(out.v[i].w==g.v[i].w);
        }
        out.mark=out.v[t.marked].l[IN].a;
        assert(out.mark>=0&&out.e[out.mark].w==1);
        assert(out.n+b.mass==t.g.n);
        assert(out.size()-out.order()<=t.g.size()-t.g.order());
        return true;
    }
};
}
