#pragma once
#include "shared.hpp"
namespace fixed_end {
template<int K>struct Solve{
    Index surface;Map<K> wire;
    Usage z;
    struct Here:Frame{int from;};
    vector<Here> frames;
    vector<Gate> pending;
    Bytes out;
    int x=0,id=0,last=-1;
    Solve(const Column&c,char k):surface(c,k),wire(surface,c){}
    int room()const{return frames.back().left+frames.back().right;}
    void issue(const Gate&g,bool early){
        auto a=g.a;
        int q=wire.publish(g);z.issued++;z.cover+=a.hi-a.lo;
        if(a.lo<=x&&x<a.hi){
            assert(!id&&early&&g.from==g.a.to&&a.delta!=0);id=q;wire.c.surprise++;
        }
    }
    void narrow(int left,int right){
        auto&f=frames.back();int old=room();
        f.left=min(f.left,left);f.right=min(f.right,right);
        if(old>room()){
            for(int i=f.release;i<int(pending.size());i++){
                assert(pending[i].a.debt==old);
                issue(pending[i],false);z.released++;
            }
            pending.resize(f.release);
        }
    }
    void close(int to){
        auto f=frames.back();int w=room();
        pending.resize(f.release);frames.pop_back();
        narrow(f.left,f.right);
        if(w<=1)return;
        int bytes=int(out.size())-f.at;
        if(bytes==1){z.one++;return;}
        Gate a{{f.x-f.left,f.x+f.right,to,x-f.x,f.at,bytes,w},f.claim,last,f.from};
        assert(wire.spans[last].lo<=a.a.lo+a.a.delta&&a.a.hi+a.a.delta<=wire.spans[last+1].lo);
        z.stored++;
        if(room()==w){
            pending.push_back(a);z.saved++;
            z.maxopen=max(z.maxopen,int(pending.size()));
        }else issue(a,true);
    }
    int go(){
        auto&v=surface.v;int p=surface.p,j=surface.start;
        x=p;auto&c=wire.c;
        out.reserve(surface.n);frames.push_back({{p,0,0,1,v[j].h,0,0},j});
        bool copied=false;
        int src=-1;
        for(;;){
            if(x==p&&!out.empty())break;
            id=last<0?0:wire.get(last,x,copied?v[j].w>1:true,copied);
            if(!copied&&last>=0){
                auto&prev=v[src];
                c.landing++;c.potential+=prev.sub>0;
                if(id){
                    j=wire.gates[id].from;c.skip++;c.saved+=prev.sub>0;
                }else{
                    j=surface.arrive(prev,x);
                    if(v[j].w==1){
                        if(wire.spans[last].code==0)c.freshwide--;
                        if(wire.spans[last].code>=0)c.fastwide--;
                    }
                }
            }
            int before=id;auto&a=v[j];
            assert(a.f<=x&&x<a.f+a.w);
            while(frames.size()>1&&frames.back().h<=a.h){
                narrow(x-a.f,a.f+a.w-x);close(j);
            }
            z.asks++;z.check+=a.w>1;
            if(id){
                auto g=wire.gates[id];Answer h=g.a;
                assert(a.w>1&&x>=h.lo&&x<h.hi&&h.at+h.bytes<=int(out.size())&&g.from==j);
                narrow(x-h.lo,h.hi-x);
                int k=out.size();out.resize(k+h.bytes);
                std::memcpy(out.data()+k,out.data()+h.at,h.bytes);
                x+=h.delta;j=h.to;last=g.last;z.hits++;z.hitbytes+=h.bytes;
                c.duplicate+=copied&&!before;c.delegated+=copied;copied=true;
                continue;
            }
            if(a.w>1){
                frames.push_back({{x,int(out.size()),x-a.f,a.f+a.w-x,a.h,int(pending.size()),last},j});
                z.ready++;z.chf=max(z.chf,int(frames.size()));
            }else assert(frames.size()==1);
            out.push_back(Byte(a.symbol));last=wire.back[j];src=j;copied=false;
            x+=a.l-a.f;
            assert(int(out.size())<=surface.n);
        }
        // A primary stop can close outstanding frames.
        while(frames.size()>1){narrow(0,1);close(surface.start);}
        assert(frames.size()==1&&pending.empty());
        wire.finish();
        return out.size();
    }
};
}
