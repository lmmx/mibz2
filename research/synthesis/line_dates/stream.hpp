#pragma once
#include "policy.hpp"
#include "levels.hpp"
namespace streamproof{
using namespace levels;
using Mask=launch::Clock::Mask;
struct Slot{
    u exit=inf,at=0,size=0,ready=0;
    std::array<u,2> stamp{};
};
struct Open{u id,off,maximum,first;};
struct Item{
    u d,s,n,t,worker,w,caller;
};
struct Engine {
    struct Load{
        std::array<u,8> weight{};
        u previous=inf,who=0;
    };
    V<u> owner;
    V<Slot> stored;
    V<Open> stack;
    V<Mask> writers;
    V<Load> service;
    V<Item> commands;
    Bytes loan;
    u left=0,alignment=0,top=0,seeds=0,groups=0,names=0,two=0,makes=0;
    char mode;
    void issue(Slot&z,u w,u caller){
        // d is available as the next cursor, s as the earlier answer's cursor.
        u n=z.size,d=left-n,s=z.at;
        assert(n>8&&s>=left);
        u x=(d+alignment)/64,y=(left-1+alignment)/64;
        u a=(s+alignment)/64,b=(s+n-1+alignment)/64;
        bool close=a==y;
        u t=mode=='O'?z.stamp[close]:0;
        if(mode=='K'||mode=='A'||mode=='B'||mode=='F')t=z.stamp[caller==1];
        if(!t){
            if(mode=='R'){
                u origin=u(loan.size())-z.at-z.size;
                u slots=12u-std::min(caller,11u);
                t=std::max(z.ready,1+(origin/64)%slots);
            }else{
                Mask avoid=(a>y?writers[a]:0u)|(b>y?writers[b]:0u);
                t=launch::Clock::next(int(z.ready),avoid);
                if(mode=='C'&&t>12-std::min(11u,caller))t=z.ready;
            }
            z.stamp[close]=t;
            makes++;
        }
        if(!stack.empty())stack.back().maximum=std::max(stack.back().maximum,t);
        writers[x]|=launch::Clock::flag(t);
        writers[y]|=launch::Clock::flag(t);
        top=std::max(top,t);
        if(t>=service.size())service.resize(t+1);
        auto&h=service[t];
        if(h.previous!=y){
            groups++;h.who=mode=='O'?std::min_element(h.weight.begin(),h.weight.end())-h.weight.begin():0;
        }
        h.previous=x;h.weight[h.who]+=n;
        commands.push_back({d,s,n,t,h.who,w,caller});
        left=d;
    }
    void run(const V<Stripe>&p,u start,u length,u bias,char choice){
        mode=choice;
        assert(p[start].cut!=inf&&p[start].width==1);
        alignment=bias;left=length;top=seeds=groups=names=two=makes=0;
        commands.clear();stored.assign(p.size(),{});owner.clear();stack.clear();
        writers.assign((length+bias+63)/64,0);service.clear();
        loan.assign(length,0xb7);
        for(u i=0;i<p.size();i++){
            assert(p[i].from==owner.size());owner.insert(owner.end(),p[i].width,i);
        }
        auto emit=[&](u i){
            auto a=p[i];
            assert(left>=a.times);
            left-=a.times;seeds+=a.times;
            std::fill_n(loan.begin()+left,a.times,a.a);
        };
        emit(start);
        u x=p[start].to;
        for(;;){
            u i=owner[x],off=x-p[i].from,w=stack.empty()?1:p[stack.back().id].width;
            auto a=p[i];
            if(w>a.width-off){
                auto f=stack.back();stack.pop_back();
                auto&z=stored[f.id];
                z.exit=x;z.size=z.at-left;z.at=left;
                z.ready=f.maximum+1;
                if(z.size>8&&(mode=='K'||mode=='A'||mode=='B'||mode=='F')){
                    u where=(length-z.at-z.size)/64;
                    u r=1;
                    if(mode=='A')r=13-std::min(12u,p[f.id].width);
                    if(mode=='K')r=12-std::min(11u,p[f.id].width-f.first);
                    z.stamp[0]=std::max(z.ready,1+where%r);
                    z.stamp[1]=mode=='K'?z.stamp[0]:std::max(z.ready,1+where%(mode=='F'?8u:11u));
                }
                if(!stack.empty())stack.back().maximum=std::max(stack.back().maximum,f.maximum);
                x+=f.off;
                names+=z.size>8;
                continue;
            }
            if(i==start){assert(stack.empty());break;}
            auto&z=stored[i];
            if(w==a.width){assert(!off);emit(i);x=a.to;continue;}
            if(z.exit==inf){
                z.at=left;
                stack.push_back({i,off,0,w});
                emit(i);x=a.to;
            }else{
                if(z.size>8)issue(z,a.width,w);
                else{
                    assert(left>=z.size&&z.at>=left);
                    left-=z.size;seeds+=z.size;
                    if(z.size)std::memcpy(loan.data()+left,loan.data()+z.at,z.size);
                }
                x=z.exit+off;
            }
        }
        assert(!left);
        for(auto&z:stored)if(z.size>8){
            assert(z.stamp[0]||z.stamp[1]);
            two+=z.stamp[0]&&z.stamp[1]&&z.stamp[0]!=z.stamp[1];
        }
    }
    struct Ledger{
        u total=0,stages=0,actual=0;
    };
    // Independent audit only. No line ownership graph used above.
    Ledger execute(const Bytes&gold,u crc){
        Ledger z;
        V<u> written(loan.size(),1);
        for(auto&k:commands){
            for(u j=0;j<k.n;j++){assert(written[k.d+j]);written[k.d+j]=0;}
        }
        V<V<u>> at(top+1);
        for(u j=0;j<commands.size();j++)at[commands[j].t].push_back(j);
        V<u> held(writers.size(),inf);
        for(u t=1;t<=top;t++)if(!at[t].empty()){
            z.stages++;
            std::fill(held.begin(),held.end(),inf);
            std::array<u,8> balance{};
            for(u i:at[t]){
                auto k=commands[i];
                for(u l=(k.d+alignment)/64;l<=(k.d+k.n-1+alignment)/64;l++){
                    assert(held[l]==inf||held[l]==k.worker);
                    held[l]=k.worker;
                }
            }
            // Reverse every level to test independence, including unchanged source bytes.
            std::reverse(at[t].begin(),at[t].end());
            for(u i:at[t]){
                auto k=commands[i];balance[k.worker]+=k.n;
                for(u l=(k.s+alignment)/64;l<=(k.s+k.n-1+alignment)/64;l++){
                    assert(held[l]==inf||held[l]==k.worker);
                }
                for(u j=0;j<k.n;j++)assert(written[k.s+j]);
                std::memcpy(loan.data()+k.d,loan.data()+k.s,k.n);
                z.total+=k.n;
            }
            for(u i:at[t]){auto k=commands[i];std::fill_n(written.begin()+k.d,k.n,1);}
            assert(balance==service[t].weight);
            z.actual+=*std::max_element(balance.begin(),balance.end());
        }
        assert(z.total+seeds==loan.size()&&loan==gold);
        u check=~0u;
        for(auto a:loan)check=feed(check,a);
        assert(~check==crc);
        return z;
    }
};
}
