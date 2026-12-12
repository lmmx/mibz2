#pragma once
#include "return.hpp"
namespace aperture{
using namespace layers;
struct Range{
    u lo=0,w=0;
    u end()const{return lo+w;}
};
struct Limit {
    u n=0,work=0,occ=0,level=0,edges=0,peak=0;
    std::array<Range,256> group{};
    V<b> channel;
    V<Range> pending;
    // Count extensions of each parent by letter. The order of parents
    // is irrelevant, as required image addresses come from the index.
    template<class T>void split(const Index&idx,u a,u h,T&out){
        n=idx.n;work=occ=level=edges=peak=0;
        pending.clear();pending.push_back({0,a});
        out.start(n,a);
        while(!pending.empty()){
            peak=std::max(peak,u(pending.size()));
            auto parent=pending.back();pending.pop_back();
            out.input(parent);
            level++;occ+=parent.w;
            channel.clear();
            u v=parent.lo,i=idx.locate(v);
            for(;;){
                auto r=idx.tab[i++];u c=r.letter();
                auto&g=group[c];
                if(!g.w){channel.push_back(b(c));g.lo=v+r.add;}
                else assert(g.end()==v+r.add);
                u q=std::min(parent.end(),r.bound());g.w+=q-v;
                out.piece(parent,v,q,c,v+r.add);
                ++work;v=q;
                if(v==parent.end())break;
            }
            for(u c:channel){
                auto&g=group[c];
                u x=std::max(g.lo,a),y=g.end();
                edges++;
                if(g.lo<a)out.early({g.lo,std::min(y,a)-g.lo});
                if(x<y){
                    if(y-x>h)pending.push_back({x,y-x});
                    else out.halt({x,y-x});
                }
                g.w=0;
            }
        }
    }
};
struct Tags{
    // 0 interior, 1 used input U, 2 stopped B, 4 early answer A1.
    Bytes flags;u a=0;
    void start(u n,u k){
        flags.assign(n,0);a=k;
    }
    void input(Range g){
        for(u x=g.lo;x<g.end();x++){assert(!flags[x]);flags[x]=1;}
    }
    void piece(Range,u,u,u,u){}
    void early(Range g){
        for(u x=g.lo;x<g.end();x++){assert(flags[x]==1);flags[x]=5;}
    }
    void halt(Range g){
        for(u x=g.lo;x<g.end();x++){assert(!flags[x]);flags[x]=2;}
    }
};
struct Residual{
    V<u> yval,xval,incoming,next;
    Bytes bwt;
    u heads=0;
    void fill(const Tags&t,const V<layers::Input>&r){
        yval.clear();xval.clear();bwt.clear();
        u x=0;
        for(auto [w,c]:r){
            u end=x+w;
            for(;x<end;x++){
                u j=t.flags[x];if(!(j&1)){
                    yval.push_back(x);bwt.push_back(b(c));
                    if(!(j&2))xval.push_back(x);
                }else if(x<t.a&&j==1)xval.push_back(x);
            }
        }
        assert(x==t.flags.size()&&xval.size()==yval.size());
        heads=std::lower_bound(xval.begin(),xval.end(),t.a)-xval.begin();
        // Direct partial LF using the residual letters and B holes.
        u n=bwt.size();
        std::array<u,256> pos{};
        for(b c:bwt)++pos[c];
        std::exclusive_scan(pos.begin(),pos.end(),pos.begin(),0u);
        next.resize(n);incoming.resize(n);
        for(u y=0;y<n;y++)next[pos[bwt[y]]++]=y;
        u count=0,slot=heads;
        for(u y=0;y<n;y++){
            if(t.flags[yval[y]]==2)incoming[y]=n+count++;
            else incoming[y]=slot++;
        }
        assert(slot==n&&count==heads);
    }
    struct Hit{u longest=0;wide paths_hash=0;};
    Hit audit(const Lap&l,const Bytes&actual)const{
        u n=next.size(),steps=0;Hit check;
        Bytes used(n,0);
        for(u x=0;x<heads;x++){
            u z=x,r=xval[x],cnt=0;
            while(z<n){
                assert(r==xval[z]);
                u y=next[z];assert(!used[y]++);
                r=l.psi[r];assert(r==yval[y]&&bwt[y]==actual[r]);
                check.paths_hash=check.paths_hash*263+bwt[y];
                z=incoming[y];steps++;cnt++;
            }
            assert(z-n<heads);
            check.paths_hash=(check.paths_hash*1000003)^wide(z-n);
            check.longest=std::max(check.longest,cnt);
        }
        assert(steps==n);return check;
    }
};
}
