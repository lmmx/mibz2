#pragma once
#define CHOICE_NO_MAIN
#include "choicelevel.cpp"
// An edge is a true strict precedence. Only between edges may
// two occurrences of the same key be identified.
struct Minor:In{
    struct Side{u a,b,original;};
    struct Zone{u low,high,w,n,original;};
    V<Side> edges;
    V<Zone> cells;
    V<u> map,ident,at;
    V<Byte> left,right,up,down;
    V<u> prev;
    u limit=0;
    void build(u l){
        limit=l;
        up.assign(a.size(),1);down.assign(a.size(),1);
        V<Byte> forward(k,1),backward(k,1);
        for(auto x:order){
            u c=ids[x];
            auto h=std::max(forward[c],up[x]);
            for(u j=first[x];j<first[x+1];j++){
                auto y=by[j];u d=ids[y];
                up[y]=std::max(up[y],Byte(h+1));
                forward[d]=std::max(forward[d],up[y]);
            }
        }
        for(auto j=order.rbegin();j!=order.rend();++j){
            auto x=*j;u c=ids[x];
            for(u z=first[x];z<first[x+1];z++){
                auto y=by[z];u d=ids[y];
                down[x]=std::max(down[x],Byte(backward[d]+1));
                backward[c]=std::max(backward[c],down[x]);
            }
        }
        // Ignore any edge that cannot occur on a violating path
        // even when every key is collapsed.
        map.assign(a.size(),nil);V<u> selected;
        for(u i=0;i<e.size();i++){
            auto [x,y]=e[i];
            if(forward[ids[x]]+backward[ids[y]]>int(limit)){
                selected.push_back(i);map[x]=map[y]=0;
            }
        }
        ident.clear();cells.clear();edges.clear();
        for(u x:order)if(map[x]!=nil){
            u t=ident.size();map[x]=t;
            if(!t||ids[ident.back()]!=ids[x])cells.push_back({t,t,a[x].w,a[x].n,ids[x]});
            cells.back().high++;ident.push_back(x);
        }
        at.resize(ident.size());
        for(u c=0;c<cells.size();c++)for(u x=cells[c].low;x<cells[c].high;x++)at[x]=c;
        for(u i:selected){
            auto [x,y]=e[i];edges.push_back({map[x],map[y],i});
        }
        std::sort(edges.begin(),edges.end(),[](auto x,auto y){
            return std::tie(x.a,x.b)<std::tie(y.a,y.b);
        });
    }
    struct Witness{
        V<u> walk,clause;
        u height=0;
    };
    void describe(Witness&z)const{
        assert(z.walk.size()>=limit);
        u lowest=nil;
        for(u s=0;s+limit<=z.walk.size();s++){
            u t=0;
            for(u j=s;j+1<s+limit;j++){
                auto u1=edges[z.walk[j]].b,u2=edges[z.walk[j+1]].a;
                assert(at[u1]==at[u2]);t+=u1!=u2;
            }
            if(t<lowest){
                z.clause.clear();lowest=t;
                for(u j=s;j+1<s+limit;j++){
                    auto u1=edges[z.walk[j]].b,u2=edges[z.walk[j+1]].a;
                    if(u1!=u2)z.clause.push_back(at[u1]);
                }
            }
        }
        assert(!z.clause.empty()&&z.clause.size()==lowest);
    }
    Witness path(const V<Byte>&free){
        left.assign(ident.size(),1);prev.assign(ident.size(),nil);
        u j=0,last=nil;
        Witness z;
        for(u c=0;c<cells.size();c++){
            auto q=cells[c];
            u best=q.low;
            for(u i=q.low;i<q.high;i++)if(left[best]<left[i])best=i;
            if(left[best]>z.height){last=best;z.height=left[best];}
            while(j<edges.size()&&edges[j].a<q.high){
                auto d=edges[j];u a=free[c]?d.a:best;
                if(left[d.b]<=left[a]){left[d.b]=left[a]+1;prev[d.b]=j;}
                j++;
            }
        }
        if(z.height<=limit)return z;
        for(u x=last;prev[x]!=nil;){
            auto j=prev[x];z.walk.push_back(j);x=edges[j].a;u c=at[x];
            if(!free[c]){
                auto best=cells[c].low;
                for(u y=best+1;y<cells[c].high;y++)if(left[y]>left[best])best=y;
                // Use the identical occurrence for a tie if possible.
                if(left[x]<left[best])x=best;
            }
        }
        assert(z.walk.size()+1==z.height);
        std::reverse(z.walk.begin(),z.walk.end());describe(z);
        for(auto c:z.clause)assert(!free[c]);
        return z;
    }
    Witness shortest(const V<Byte>&free){
        constexpr Byte big=64;
        V<Byte> last(ident.size(),0),now(ident.size());
        V<u> parent(limit*edges.size(),nil);
        V<u> best(cells.size());
        V<u> prior(ident.size(),nil),next(ident.size(),nil);
        for(u r=0;r<limit;r++){
            std::fill(now.begin(),now.end(),big);
            std::fill(next.begin(),next.end(),nil);
            for(u c=0;c<cells.size();c++){
                auto q=cells[c];best[c]=q.low;
                for(u x=q.low+1;x<q.high;x++)if(last[x]<last[best[c]])best[c]=x;
            }
            for(u j=0;j<edges.size();j++){
                auto d=edges[j];u a=d.a;
                Byte t=last[a];u c=at[a];
                if(!free[c]&&last[best[c]]+1<t){a=best[c];t=last[a]+1;}
                if(t<now[d.b]){
                    now[d.b]=t;
                    next[d.b]=j;
                    parent[r*edges.size()+j]=prior[a];
                }
            }
            prior.swap(next);last.swap(now);
        }
        Witness z;
        auto it=std::min_element(last.begin(),last.end());
        if(it==last.end()||*it==big)return z;
        auto j=prior[it-last.begin()];z.height=limit+1;
        for(u s=limit;s;s--){
            assert(j!=nil);z.walk.push_back(j);j=parent[(s-1)*edges.size()+j];
        }
        std::reverse(z.walk.begin(),z.walk.end());describe(z);
        assert(z.clause.size()==*it);
        for(auto c:z.clause)assert(!free[c]);
        return z;
    }
};
