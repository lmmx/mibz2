#pragma once
#include "grow.hpp"
namespace feedback{
// A split caps a strip before the common refinement of the two axes.
// Internal primary singleton inherited from paths::Order.
inline GraphInput capped(const GraphInput&in,int width){
    if(!width)return in;
    GraphInput out;out.p=in.p;out.n=in.n;
    VI start;
    start.reserve(in.e.size()+1);
    for(auto x:in.e){
        start.push_back(out.e.size());
        int left=x.w;
        while(left){
            int count=(left+width-1)/width;
            int w=(left+count-1)/count;
            int b=x.w-left;
            out.L.push_back(out.e.size());
            out.e.push_back({x.f+b,x.l+b,w,x.word});
            left-=w;
        }
    }
    start.push_back(out.e.size());
    for(auto j:in.F)for(int i=start[j];i<start[j+1];i++)out.F.push_back(i);
    return out;
}
// A fragment began with one cut edge and followed exactly one sequence
// of transitions. It is never coalesced with a neighbour, even when the
// histories happen to agree. Price actual interval actions and exits.
struct Fragment{
    int id,len,steps;
};
struct Geom{
    int split=0,exits=0,live=0,earliest=0,flight=0,one=0,letters=0;
    int maxlen=0,largest=0,mass=0,whole=0,splitx=0,longs=0;
    int word=0,maxIn=0,record=0;
    int64_t links=0,moved=0;
    explicit Geom(const Graph&g,const VI&order){
        auto pos=ranks(order);
        int n=g.arcs.size();
        vector<vector<Fragment>> cargo(n);
        int initial=0;
        for(int i=0;i<n;i++){
            auto a=g.arcs[i];
            if(pos[a.tail]>=pos[a.head]){
                cargo[i].push_back({live,a.len,0});
                live+=a.len;initial++;
            }
        }
        VI cover;
        cover.resize(live);
        int active=initial;
        vector<Fragment> handles;
        for(int v:order){
            handles.clear();auto&vert=g.mark[v];
            g.each(vert.in,[&](Port,int k){
                handles.insert(handles.end(),cargo[k].begin(),cargo[k].end());
                cargo[k].clear();
            });
            int start=0;
            maxIn=max(maxIn,int(handles.size()));
            for(auto&h:handles)++h.steps;
            links+=handles.size();moved+=vert.w;
            g.each(vert.out,[&](Port arc,int k){
                auto &to=cargo[k];int need=arc.len;
                bool cut=pos[arc.tail]>=pos[arc.head];
                while(need){
                    assert(start<int(handles.size()));
                    auto &p=handles[start];int len=min(p.len,need);
                    if(len!=p.len){split++;active++;}
                    if(cut){
                        exits++;active--;mass+=len;letters+=p.steps;
                        assert(!cover[p.id]);cover[p.id]=len;
                        one+=len==1;
                        whole+=p.steps==1;
                        longs+=p.steps>8;
                        record+=(p.steps+7)/8;
                        word+=len*((p.steps+7)/8);
                        largest=max(largest,len);
                        maxlen=max(maxlen,p.steps);
                    }else{
                        to.push_back({p.id,len,p.steps});
                    }
                    p.id+=len;p.len-=len;need-=len;
                    if(!p.len)start++;
                }
            });
            assert(start==int(handles.size()));
            flight=max(flight,active);
        }
        for(int x=0;x<live;){assert(cover[x]);x+=cover[x];}
        assert(exits==split+initial&&split<=n-g.r&&!active&&live==mass&&moved==g.n);
    }
};
}// namespace feedback
