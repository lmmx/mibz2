#include "avoidance.hpp"
// A verifier for paying for a touched run, even when it crosses
// from one role to the other many times. No charge at A's one cut.
namespace groupcuts {
using namespace avoidance;
struct Engine {
    struct Vertex{u start=0,end=0,it=0,level=0,paid=0;};
    struct Arc{u y,mate,cap;};
    struct Gate{u from,to,fee;};
    static constexpr u high=1u<<30;
    V<Vertex> v;V<Arc> e;V<Gate> gates;V<u> charge,list;
    u n=0,a=0,s=0,k=0,price=0,paid=0,minlayer=0;
    void link(u x,u y,bool fee){
        assert(x!=y);
        gates.push_back({x,y,u(fee)});v[x].end++;v[y].end++;
    }
    void build(const Block&z,const Lap&l,const Widths&w,u low){
        n=z.n;a=low;price=paid=0;s=n;k=0;
        list.clear();v.assign(n+2*z.runs.size()+1,{});gates.clear();
        u label=s+1;
        auto ok=[&](u x){return w.budget[x]>1;};
        for(auto q:z.runs){
            u lo=std::max(a,q.x),hi=q.x+q.w;
            if(lo>=hi)continue;
            u m=0;
            for(u x=lo;x<hi;x++)if(ok(x)){
                m++;k++;u y=l.psi[x];
                if(y>=a){assert(ok(y));link(y,x,false);}
            }
            if(!m||hi-lo==1)continue;
            bool mixed=m<hi-lo;
            auto in=mixed?s:label++,out=label++;
            link(in,out,true);
            for(u x=lo;x<hi;x++)if(ok(x)){
                if(!mixed)link(x,in,false);
                link(out,x,false);
            }
        }
        v.resize(label);
        u total=0;for(auto&j:v){auto m=j.end;j.start=j.end=total;total+=m;}
        assert(total==2*gates.size());
        charge.clear();e.resize(total);
        for(auto g:gates){
            u x=v[g.from].end++,y=v[g.to].end++;
            if(g.fee)charge.push_back(x);
            e[x]={g.to,y,g.fee?0:high};e[y]={g.from,x,0};
        }
    }
    bool search(){
        for(auto x:list)v[x].level=0;
        list.clear();minlayer=high;
        auto step=[&](u x,u l){
            auto&r=v[x];
            r.level=l;r.it=r.start;list.push_back(x);
            if(x<n&&!r.paid)minlayer=l;
        };
        step(s,1);
        for(u j=0;j<list.size();j++){
            u x=list[j],l=v[x].level;
            if(l>=minlayer)break;
            for(u t=v[x].start;t<v[x].end;t++)if(auto f=e[t];f.cap&&!v[f.y].level)step(f.y,l+1);
        }
        return minlayer!=high;
    }
    u push(u x,u total){
        auto&r=v[x];
        if(r.level==minlayer){
            if(x>=n||r.paid)return 0;
            r.paid=1;return 1;
        }
        u used=0;
        for(auto&t=r.it;t!=r.end;t++){
            auto&a=e[t];
            if(!a.cap||v[a.y].level!=r.level+1)continue;
            auto z=push(a.y,std::min(a.cap,total-used));
            used+=z;a.cap-=z;e[a.mate].cap+=z;
            if(used==total)break;
        }
        return used;
    }
    struct Record{u loss=0,mixed=0,cuts=0,bound=0,phases=0,max=0;wide touched=0;};
    Record solve(u value){
        Record t;
        for(auto j:charge)e[j].cap+=value-price;
        price=value;
        while(search()){
            t.phases++;t.max=std::max(t.max,minlayer);t.touched+=list.size();
            assert(minlayer<10000);
            auto z=push(s,high);assert(z);
            paid+=z;
        }
        t.bound=paid;
        return t;
    }
    void check(const Block&z,const Lap&l,const Widths&w,Record&t)const{
        // Check conservation over separately recorded forward arcs,
        // and usage at every sink. No dependence on the push histories.
        V<int> bal(v.size());u terminal=0;
        V<u> nxt(v.size());for(u i=0;i<v.size();i++)nxt[i]=v[i].start;
        for(auto [x,y,fee]:gates){
            auto i=nxt[x]++,j=nxt[y]++;
            assert(e[i].y==y&&e[j].y==x&&e[i].mate==j&&e[j].mate==i);
            u f=e[j].cap;assert(e[i].cap+f==(fee?price:high));
            bal[x]+=int(f);bal[y]-=int(f);
        }
        for(u x=0;x<v.size();x++){
            assert(v[x].paid<=1&&(!v[x].paid||(x>=a&&x<n&&w.budget[x]>1)));
            terminal+=v[x].paid;
            assert(bal[x]+int(v[x].paid)==(x==s?int(t.bound):0));
        }
        assert(terminal==t.bound);
        auto on=[&](u x){return w.budget[x]>1&&!v[x].level;};
        u used=0;
        for(auto g:z.runs){
            u lo=std::max(a,g.x),hi=g.x+g.w;
            if(hi<=lo)continue;
            u active=0;
            for(u x=lo;x<hi;x++){
                bool live=on(x);
                if(live){active++;assert(on(l.psi[x]));}
                t.cuts+=x>lo&&live!=on(x-1);
            }
            used+=active;t.mixed+=active&&active<hi-lo;
        }
        t.loss=k-used;
        assert(t.loss+price*t.mixed==t.bound);
    }
};
struct One{
    Engine d;
    Limit g;
    Index idx;
    Widths w;
    void run(u i,const Block&z,const Lap&l){
        idx.set(from(z));u a=(z.n+39)/40;
        g.split(idx,a,1,w);d.build(z,l,w,a);
        for(u p=1;p<=128;p*=2){
            auto t=d.solve(p);d.check(z,l,w,t);
            std::cout<<i;
            for(u k:{p,d.k+a,t.loss,t.mixed,t.cuts,t.bound,t.phases,t.max})std::cout<<'\t'<<k;
            std::cout<<'\t'<<t.touched<<'\n';
        }
    }
};
}
int main(int argc,char**argv){
    assert(argc==3);groupcuts::One t;unsigned lane=std::atoi(argv[2]);
    std::cout<<"i\tp\tstart\tloss\tmixed\tcuts\tdual\trounds\tdeep\tvisited\n";
    payload::each(argv[1],[&](auto i,const auto&z,const auto&l,const auto&){if(i%3+1==lane)t.run(i,z,l);});
}
