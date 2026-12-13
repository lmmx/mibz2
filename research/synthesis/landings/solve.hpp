#pragma once
#include "incoming.hpp"
namespace incoming {
struct Solve{
    Index surface;Router wire;
    Usage z;
    vector<Frame> frames;
    vector<Gate> pending;
    Bytes out;
    Solve(const Column&c,char k):surface(c,k),wire(surface){}
    int room()const{return frames.back().left+frames.back().right;}
    void issue(const Gate&g){
        auto a=g.a;
        wire.install(g);z.issued++;z.cover+=a.hi-a.lo;
    }
    void narrow(int left,int right){
        auto&f=frames.back();int old=room();
        f.left=min(f.left,left);f.right=min(f.right,right);
        if(old>room()){
            for(int i=f.release;i<int(pending.size());i++){
                assert(pending[i].a.debt==old);
                issue(pending[i]);z.released++;
            }
            pending.resize(f.release);
        }
    }
    void close(int x,int to){
        auto f=frames.back();int w=room();
        pending.resize(f.release);frames.pop_back();
        narrow(f.left,f.right);
        if(w<=1)return;
        int bytes=int(out.size())-f.at;
        if(bytes==1){z.one++;return;}
        Gate a{{f.x-f.left,f.x+f.right,to,x-f.x,f.at,bytes,w},f.x};
        z.stored++;
        if(room()==w){
            pending.push_back(a);z.saved++;
            z.maxopen=max(z.maxopen,int(pending.size()));
        }else issue(a);
    }
    int go(){
        auto&v=surface.v;int p=surface.p,x=p,j=surface.start,last=0;
        out.reserve(surface.n);frames.push_back({p,0,0,1,v[j].h,0,0});
        for(;;){
            auto&a=v[j];
            assert(a.f<=x&&x<a.f+a.w);
            wire.arrive(last,x);
            while(frames.size()>1&&frames.back().h<=a.h){
                narrow(x-a.f,a.f+a.w-x);close(x,j);
            }
            if(x==p&&!out.empty())break;
            z.asks++;z.check+=a.w>1;
            int id=wire.act(x,a.w>1);
            if(id){
                Answer h=wire.gates[id].a;
                assert(a.w>1&&x>=h.lo&&x<h.hi&&h.at+h.bytes<=int(out.size()));
                narrow(x-h.lo,h.hi-x);
                int k=out.size();out.resize(k+h.bytes);
                std::memcpy(out.data()+k,out.data()+h.at,h.bytes);
                x+=h.delta;j=h.to;last=id;z.hits++;z.hitbytes+=h.bytes;
                continue;
            }
            if(a.w>1){
                frames.push_back({x,int(out.size()),x-a.f,a.f+a.w-x,a.h,int(pending.size()),0});
                z.ready++;z.chf=max(z.chf,int(frames.size()));
            }else assert(frames.size()==1);
            out.push_back(Byte(a.symbol));last=j+1;
            x+=a.l-a.f;j=surface.arrive(a,x);
            assert(int(out.size())<=surface.n);
        }
        assert(frames.size()==1&&pending.empty());
        wire.finish();
        return out.size();
    }
};
}
