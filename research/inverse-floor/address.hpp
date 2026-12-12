#pragma once
#include "borrow.hpp"
namespace address{
using namespace borrow;
using S=Encode::Stripe;
struct Rank{
    struct Cell{wide mask;u before;};
    V<Cell> v;
    void build(const V<S>&s,u n){
        v.assign((n+63)/64,{});
        for(auto&q:s)v[q.from>>6].mask|=wide(1)<<(q.from&63);
        u p=0;
        for(auto&c:v){c.before=p;p+=std::popcount(c.mask);}
        assert(p==s.size());
    }
    u at(u x)const{
        const auto&c=v[x>>6];
        return c.before+std::popcount(c.mask&(~wide(0)>>(63-(x&63))))-1;
    }
};
struct Prices{
    std::array<u,4> fixed{};
    u rare=0,more=0,search=0,frames=0,fresh=0,joins=0,copy=0,live=0,find=0,slots=0;
    // First floor in each histogram. Last bin includes all larger strides.
    static constexpr u cut[]={0,1,2,3,4,8,16,32,64,128,256,512,1024,2048,4096,8192,16384};
    static constexpr u count=std::size(cut);
    static constexpr const char*labels[]={"fresh","cross","distance","target","toS","toW","room","caller"};
    std::array<std::array<u,count>,std::size(labels)> hist{};
    void tally(u group,u h){hist[group][std::upper_bound(cut,cut+count,h)-cut-1]++;}
};
struct Walk{
    Rank r;Prices c;
    struct Mark{
        u at=inf,mass=0,visits=0;
        bool operator==(const Mark&)const=default;
    };
    V<Mark> m;
    struct Frame{u id,x,paid;};
    V<Frame> frames;
    V<u> tile;
    u n=0,paid=0;
    void start(const V<S>&p,u total){
        c={};n=total;paid=0;
        tile.assign(n,0);m.assign(p.size(),{});frames.clear();
        r.build(p,n);
        for(auto&v:p)if(v.width>1)c.slots+=(v.width+255)/256;
    }
    void fixed(const V<S>&p,const Segments&g){
        std::array<u,256> next{},at=g.c;
        for(u a=0;a<256;a++)if(g.h[a])next[a]=r.at(g.c[a]);
        // Use the **original** letter for the bucket, including a
        // count step with a substituted (or empty) emitted word.
        u j=0;
        for(auto&t:p){
            while(j+1<g.runs.size()&&g.runs[j+1].x<=t.from)j++;
            u a=g.runs[j].a;
            u&id=next[a],y=at[a];at[a]+=t.width;
            while(p[id].from+p[id].width<=y){id++;c.search++;}
            assert(y==t.to&&r.at(y)==id&&p[id].from<=y);
            u off=y-p[id].from;
            c.fixed[2*u(t.width>1)+u(p[id].width>1)]++;
            c.tally(0,off);
            c.more+=off>=256;
            c.rare+=(t.times!=1);
        }
        for(u a=0;a<256;a++)assert(at[a]==g.c[a]+g.h[a]);
    }
    void dynamic(const V<S>&p,u id,u dx){
        auto&v=m[id];assert(v.at!=inf&&dx<p[id].width);
        u x=v.at+dx,k=r.at(x),start=r.at(v.at);
        assert(k>=start&&p[k].from<=x&&x<p[k].from+p[k].width);
        c.tally(1,k-start);c.tally(2,dx);c.tally(3,x-p[k].from);
        c.tally(p[k].width==1?4:5,k-start);
        c.live+=(k!=start&&((v.at>>6)!=(x>>6)));
        c.tally(6,p[k].width-(x-p[k].from));
        c.tally(7,p[id].width);
    }
    void run(const V<S>&p,const V<u>&roots){
        for(u head:roots){
            auto&first=p[head];assert(first.cut!=inf&&first.width==1);
            u x=first.to;c.fresh++;paid++;
            for(;;){
                assert(x<n);u id=r.at(x);c.find++;
                const auto&t=p[id];auto&v=m[id];u dx=x-t.from;
                assert(dx<t.width);
                u w=frames.empty()?1:p[frames.back().id].width;
                if(!frames.empty()&&w>t.width-dx){
                    auto z=frames.back();frames.pop_back();auto&old=m[z.id];
                    assert(old.at==inf&&paid>z.paid);
                    old.at=x;old.mass=paid-z.paid;
                    dynamic(p,z.id,z.x);
                    x+=z.x;continue;
                }
                if(t.cut!=inf)break;
                if(t.width>1){assert(tile[x]==0);tile[x]=w;}
                v.visits++;
                if(v.at!=inf){
                    dynamic(p,id,dx);x=v.at+dx;paid+=v.mass;c.copy++;
                }else{
                    if(t.width>w){
                        frames.push_back({id,dx,paid});c.frames++;
                    }else if(t.width>1){assert(!dx&&v.visits==1);c.joins++;}
                    paid++;x=t.to;c.fresh++;assert(v.visits==1);
                }
                assert(paid<=n);
            }
        }
        assert(paid==n&&c.find==c.frames+c.fresh+c.copy);
        for(u i=0;i<p.size();i++){
            auto&t=p[i];auto&v=m[i];
            if(t.width>1){
                u j=0,visits=0;
                while(j<t.width){auto w=tile[t.from+j];assert(w);j+=w;visits++;}
                assert(j==t.width&&visits==v.visits&&((v.visits==1)==(v.at==inf)));
            }
        }
        assert(c.fresh==p.size());
    }
};
}
