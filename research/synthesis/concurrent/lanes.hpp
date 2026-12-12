#pragma once
#include "../addresses/defer.hpp"
namespace simultaneous{
using namespace deferred;
using VI=vector<int>;
struct Product{int id,start,end=-1;Bytes word;};
struct Frame{
    int x,at,left,right,j,release,claim;
    int size()const{return left+right;}
};
struct Answer{
    int lo,hi,to,delta,job,at,bytes,debt;
};
struct Lane{
    int x=-1,j=-1,job=-1;
    vector<Frame> stack;
    vector<Answer> pending;
    VI claims;
    int stalled=0;
};
struct Counts{
    int cuts=0,calls=0,closes=0,hit=0,other=0,published=0,peak=0;
    int64_t rounds=0,wait=0,tail=0,saved=0,attempt=0;
    int most=0,peakbusy=0;
};
struct Engine{
    Index surface;
    int mode,lanes,task=0,live=0;
    vector<Lane> jobs;
    vector<Product> pool;
    vector<Answer> addr;
    VI at,starts;
    vector<uint64_t> busy;
    Counts z;
    Engine(const Column&c,char key,int policy,int stride,int width):
        surface(c,key),mode(policy),lanes(width),jobs(lanes),at(c.n,-1),starts(surface.v.size(),-1),busy(surface.v.size()){
        assert(lanes>0&&lanes<=64&&stride>=1);
        VI order;
        auto&v=surface.v;
        for(int j=0;j<int(v.size());j++)if(v[j].w==1)order.push_back(j);
        std::sort(order.begin(),order.end(),[&](int x,int y){return v[x].l<v[y].l;});
        for(int i=0;i<int(order.size());i+=stride)starts[order[i]]=0;
        starts[surface.start]=0;
        for(int i=0;i<int(v.size());i++)if(starts[i]>=0){
            starts[i]=pool.size();pool.push_back({starts[i],i,-1,{}});
        }
        z.cuts=pool.size();
    }
    void debit(int id,int n){
        auto&a=addr[id];a.debt-=n;
        assert(a.debt>=0);
        if(!a.debt)live--;
    }
    void owe(Lane&l,int id){
        if(l.stack.back().size()==1)debit(id,1);
        else l.claims.push_back(id);
    }
    void publish(Lane&l,const Answer&a){
        int id=addr.size();addr.push_back(a);
        for(int j=a.lo;j<a.hi;j++){assert(at[j]<0);at[j]=id;}
        z.published++;live++;z.peak=max(z.peak,live);
        owe(l,id);
    }
    void narrow(Lane&l,int left,int right){
        auto&f=l.stack.back();
        int old=f.size();f.left=min(f.left,left);f.right=min(f.right,right);
        if(f.size()<old){
            for(int i=f.release;i<int(l.pending.size());i++){
                assert(l.pending[i].debt==old);publish(l,l.pending[i]);
            }
            l.pending.resize(f.release);
        }
    }
    void close(Lane&l,int lane){
        Frame f=l.stack.back();int w=f.size();
        for(int i=f.claim;i<int(l.claims.size());i++)debit(l.claims[i],w);
        l.claims.resize(f.claim);l.pending.resize(f.release);l.stack.pop_back();
        busy[f.j]&=~(uint64_t(1)<<lane);
        narrow(l,f.left,f.right);
        int bytes=int(pool[l.job].word.size())-f.at;
        if(w<=1||bytes==1)return;
        Answer a{f.x-f.left,f.x+f.right,l.j,l.x-f.x,l.job,f.at,bytes,w};
        if(l.stack.back().size()==w)l.pending.push_back(a);
        else publish(l,a);
    }
    bool stop(int j,int x)const{
        if(!mode)return true;
        for(uint64_t mask=busy[j];mask;mask&=mask-1){
            auto&other=jobs[__builtin_ctzll(mask)];
            int i=other.stack.size()-1;
            while(i>0&&other.stack[i].j!=j)i--;
            assert(i>0);
            auto&f=other.stack[i];
            if(x>=f.x-f.left&&x<f.x+f.right)return true;
        }
        return false;
    }
    bool step(int lane){
        auto&l=jobs[lane];auto&v=surface.v;
        if(l.job<0){
            if(task==int(pool.size())){z.tail++;return false;}
            l.job=task++;l.j=pool[l.job].start;l.x=v[l.j].f;
            l.stack.push_back({l.x,0,0,1,l.j,0,0});
        }
        auto&out=pool[l.job].word;
        int j=l.j,x=l.x;auto&a=v[j];
        assert(x>=a.f&&x<a.f+a.w);
        if(l.stack.size()>1&&a.h>=v[l.stack.back().j].h){
            narrow(l,x-a.f,a.f+a.w-x);close(l,lane);z.closes++;return true;
        }
        if(starts[j]>=0&&!out.empty()){
            assert(l.stack.size()==1&&l.pending.empty()&&l.claims.empty());
            l.stack.clear();pool[l.job].end=starts[j];l.job=-1;
            return true;
        }
        if(a.w>1){
            if(at[x]>=0){
                int id=at[x];auto h=addr[id];
                assert(h.debt>0&&h.lo<=x&&x<h.hi);
                narrow(l,x-h.lo,h.hi-x);owe(l,id);
                int k=out.size();out.resize(k+h.bytes);
                auto&donor=pool[h.job].word;
                assert(h.at+h.bytes<=(h.job==l.job?k:int(donor.size())));
                std::memcpy(out.data()+k,donor.data()+h.at,h.bytes);
                l.x+=h.delta;l.j=h.to;z.calls++;z.hit++;z.other+=h.job!=l.job;
                return true;
            }
            if(busy[j]){
                z.attempt++;
                if(stop(j,x)){
                    z.wait++;z.most=max(z.most,++l.stalled);return true;
                }
                z.saved++;
            }
            assert(!(busy[j]&(uint64_t(1)<<lane)));
            busy[j]|=uint64_t(1)<<lane;
            z.peakbusy=max(z.peakbusy,__builtin_popcountll(busy[j]));
            l.stack.push_back({x,int(out.size()),x-a.f,a.f+a.w-x,j,int(l.pending.size()),int(l.claims.size())});
        }else assert(l.stack.size()==1);
        l.stalled=0;
        out.push_back(Byte(a.symbol));l.x+=a.l-a.f;l.j=surface.arrive(a,l.x);
        if(a.w>1&&mode>=2){
            auto&b=v[l.j];narrow(l,l.x-b.f,b.f+b.w-l.x);
        }
        z.calls++;
        return true;
    }
    Bytes run(){
        for(;;){
            int available=0;int64_t total=z.wait;
            for(int k=0;k<lanes;k++){
                auto t=z.wait;available+=step(k);
                if(z.wait==t)jobs[k].stalled=0;
            }
            if(!available){z.tail-=lanes;break;}
            z.rounds++;assert(z.wait-total<available);
        }
        assert(!live&&z.rounds*lanes==z.calls+z.cuts+z.closes+z.wait+z.tail);
        Bytes v;v.reserve(surface.n);int start=starts[surface.start];
        int q=start,steps=0;
        do{auto&b=pool[q];v.insert(v.end(),b.word.begin(),b.word.end());q=b.end;steps++;assert(steps<=z.cuts);}
        while(q!=start);
        assert(steps==z.cuts&&int(v.size())==surface.n);
        return v;
    }
};
}
