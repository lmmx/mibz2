#pragma once
#include "just.hpp"
#include <cmath>
namespace front{
using namespace just;
struct Demand{
    V<u> begin,amount,ready,bytes;
    u m=0,f=0,maxops=0,maxbytes=0;
    Bytes output;
    void derive(const Delivery&d,const Bytes&speed){
        output.clear();begin.resize(d.m);amount.resize(d.m);
        f=d.active;m=d.m;
        u count=0,prev=256;
        for(u i=0;i<m;i++){
            auto v=d.cursor[i];
            auto w=decode(d.s[v/16],v%16);begin[i]=u(output.size());
            for(u a=0;a<w.d;a++){
                auto x=b(w.word>>16);w.word<<=8;
                if(count==4){output.insert(output.end(),x,b(prev));count=0;prev=256;}
                else{output.push_back(x);count=x==prev?count+1:1;prev=x;}
            }
            amount[i]=output.size()-begin[i];
        }
        assert(count!=4);
        ready.assign(m+1,0);bytes.assign(m+1,0);maxops=maxbytes=0;
        u pending=0,queue=0;
        // A store with width at most 32 is released for each full
        // 32B chunk and one for each set bit of the residual.
        for(u i=0;i<m;i++){
            assert(pending<=speed[i]); // specific to this trace
            ready[i+1]=ready[i]+speed[i]-pending;
            pending=amount[i]/32+std::popcount(amount[i]&31);
            queue=amount[i];
            maxops=std::max(maxops,pending);maxbytes=std::max(maxbytes,queue);
            bytes[i+1]=bytes[i]+pending;
        }
    }
    struct Trial{
        u need=0,miss=0,gaps=0,peak=0,prefix=0,needed=0,heavy=0,groups=0,first=0,last=0;
        double exact=0,cover=0,simple=0;
        V<u> cuts,rank,order;
    };
    Trial price(const Delivery&d,u startup)const{
        Trial z;z.rank.resize(f);
        double log=0;
        auto factorial=[](u v)->double{return std::lgamma(v+1)/std::log(2.0);};
        for(u j=0;j<f;j++){
            auto i=d.first[j];auto free=ready[i];
            if(2*(j+1)>free)z.need=std::max(z.need,2*(j+1)-free);
            auto limit=z.rank[j]=std::min(f,(startup+free)/2);
            if(limit<=j){z.miss++;continue;}
            log+=std::log2(double(limit-j));
            if(limit<f){z.prefix=i+1;z.needed=j+1;}
        }
        if(z.miss)return z;
        z.exact=factorial(f)-log;
        z.cover=z.exact+std::log2(std::log(2.0)*factorial(f)+1);
        z.simple=factorial(f);z.cuts.push_back(0);
        for(u j=0;j<f;){
            u end=z.rank[j];assert(end>j);
            z.groups++;z.last=end-j;
            if(!j)z.first=z.last;
            z.simple-=factorial(z.last);
            for(u h=j;h<end;h++)z.order.push_back(d.cursor[d.first[h]]>>4);
            std::sort(z.order.begin()+j,z.order.end());
            z.cuts.push_back(end);j=end;
        }
        assert(z.order.size()==f);
        return z;
    }
    void replay(const Delivery&d,const Bytes&speed,u startup,const Trial&z)const{
        // Only the supplier list, its contents and the number of slots
        // to run before launch are available to the writer. The ordering
        // check charges both stores even for a single used byte.
        V<Slot> table(d.s.size());Bytes marked(d.s.size(),0);u placed=0;
        auto install=[&](u room){
            auto stop=std::min(2*f,placed+room);
            while(placed<stop){
                u y=z.order[placed/2],part=(placed%2)*8;
                assert(!marked[y]);
                std::memcpy(table[y].a+part,d.s[y].a+part,32);
                if(part)marked[y]=1;
                placed++;
            }
        };
        install(startup);
        u x=d.primary,touched=0,prev=256,count=0;
        Bytes loan(output.size()),pending;
        auto pay=[&](u room){
            u at=0;
            while(at<pending.size()){
                assert(room);room--;
                auto width=std::min(32u,std::bit_floor(u(pending.size())-at));
                assert(touched+width<=loan.size());
                std::memcpy(loan.data()+touched,pending.data()+at,width);
                touched+=width;at+=width;
            }
            pending.clear();return room;
        };
        for(u i=0;i<m;i++){
            auto y=x&address;
            assert(y==d.cursor[i]&&marked[y/16]);
            install(pay(speed[i]));
            auto&r=table[y/16];x=r.a[y%16];
            auto w=decode(r,y%16);
            for(u a=0;a<w.d;a++){
                b p=b(w.word>>16);w.word<<=8;
                if(count==4){pending.insert(pending.end(),p,b(prev));prev=256;count=0;}
                else{pending.push_back(p);count=p==prev?count+1:1;prev=p;}
            }
            assert(pending.size()==amount[i]);
        }
        assert(pay(bytes[m]-bytes[m-1])==0);
        assert((x&address)==d.primary&&loan==output&&placed==f*2&&touched==output.size());
        u crc=~0u;for(b c:loan)crc=feed(crc,c);assert(~crc==d.expected);
    }
};
}
