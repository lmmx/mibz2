#pragma once
#include "reorder.hpp"
namespace just{
using namespace reorder;
struct Delivery{
    u n=0,primary=0,expected=0,m=0,active=0;
    V<Slot>s;
    V<u> cursor,next,index,first;
    Bytes ticks,fresh;
    void load(std::ifstream&input,u i){
        u h[4];input.read((char*)h,sizeof(h));assert(input&&i==h[0]);
        n=h[1];primary=h[2];expected=h[3];
        s.resize((n+15)/16);input.read((char*)s.data(),s.size()*64);assert(input);
        // Use only relative pointer values to get the preparer's order.
        cursor.clear();u x=primary;
        do{
            cursor.push_back(x);
            x=s[x>>4].a[x&15]&0x3fffffff;
            assert(x<n&&cursor.size()<=n);
        }while(x!=primary);
        m=cursor.size();ticks.assign(m,4);fresh.assign(m,0);
        index.assign(s.size(),m);next.resize(m);
        for(u j=m;j--;){
            u y=cursor[j]>>4;
            next[j]=index[y];index[y]=j;
        }
        first.clear();
        for(u j=0;j<m;j++)if(index[cursor[j]>>4]==j){
            fresh[j]=1;first.push_back(j);
        }
        active=first.size();
    }
    u charge(u cap,u delta){
        Deadlines schedule(m);
        for(u j=0;j<std::min(cap,active);j++)schedule.add(first[j]);
        u misses=0;
        for(u j=0;j<m;j++){
            if(schedule.has(j))schedule.erase(j);
            else{
                assert(delta==8||ticks[j]==12);
                ticks[j]+=delta;misses++;
            }
            auto f=next[j];
            if(f<m){
                if(schedule.size<cap)schedule.add(f);
                else if(schedule.last()>f){schedule.erase(schedule.last());schedule.add(f);}
            }
        }
        assert(!schedule.size);
        return misses;
    }
    struct Lead{u forward=0,back=0,rotate=0;};
    Lead sorted(const Bytes&service)const{
        V<u> time(m);std::exclusive_scan(service.begin(),service.end(),time.begin(),0u);
        V<int> due;
        for(u j:index)if(j<m)due.push_back(int(time[j]));
        assert(due.size()==active);
        Lead lim;
        for(u round=0;round<2;round++){
            int x=0,prefix=-int(2*active);
            int n=active;
            V<int> suffix(n);
            for(int j=n-1;j>=0;j--){x=std::max(x,2*(j+1)-due[j]);suffix[j]=x;}
            if(!round)lim.forward=x;else lim.back=x;
            int best=x;
            for(int j=0;j<n;j++){
                best=std::min(best,std::max(prefix+2*n,suffix[j])-2*j);
                prefix=std::max(prefix,2*(j+1)-due[j]);
            }
            assert(best>=2);
            if(!round)lim.rotate=best;else lim.rotate=std::min(lim.rotate,u(best));
            std::reverse(due.begin(),due.end());
        }
        return lim;
    }
    struct Status{
        u work=0,out=0,stores=0,lines=0,drain=0,peak=0,maxbytes=0,bursts=0,paid=0;
        wide fold=0;
    };
    // Two stores per first line. One store per power-of-two chunk
    // of newly visible output (1..32 B). The writer can make progress
    // only while a current request is outstanding or at either end.
    Status replay(const Bytes&service,const Bytes&truth)const{
        Status r;
        V<Slot> table(s.size());Bytes present(s.size(),0);
        Bytes materialized(truth.size()),literal;
        V<b> lengths;u from=0,done=0;
        u x=primary;
        auto place=[&](u y){
            assert(y<s.size()&&!present[y]);present[y]=1;
            std::memcpy(table[y].a,s[y].a,32);std::memcpy(table[y].a+8,s[y].a+8,32);
            r.lines++;
        };
        auto settle=[&](){
            assert(from<lengths.size());auto w=lengths[from++];
            assert(w<=32&&std::has_single_bit(w)&&done+w<=truth.size());
            std::memcpy(materialized.data()+done,literal.data()+done,w);done+=w;
        };
        place(cursor[0]>>4);r.paid=2;
        u last=256,count=0,used=0;
        for(u j=0;j<m;j++){
            auto y=x&address;
            assert(y==cursor[j]&&present[y>>4]);
            auto available=service[j];
            if(j+1<m&&fresh[j+1]){
                place(cursor[j+1]>>4);
                assert(available>=2);available-=2;
            }
            while(available&&from<lengths.size()){settle();available--;}
            r.work+=service[j];r.paid+=service[j];
            // Letters, new count instructions and the next real pointer
            // become available only when the response returns.
            auto&line=table[y>>4];x=line.a[y&15];auto step=decode(line,y&15);
            auto start=u(literal.size());
            used+=step.d;
            for(u h=0;h<step.d;h++){
                auto c=b(step.word>>16);step.word<<=8;
                if(count==4){
                    literal.insert(literal.end(),c,b(last));last=256;count=0;
                }else{
                    literal.push_back(c);
                    count=c==last?count+1:1;last=c;
                }
            }
            u remaining=u(literal.size())-start;r.bursts+=remaining>3;
            while(remaining){
                auto w=std::min(32u,std::bit_floor(remaining));lengths.push_back(w);remaining-=w;
            }
            r.peak=std::max(r.peak,u(lengths.size())-from);
            r.maxbytes=std::max(r.maxbytes,u(literal.size())-done);
        }
        while(from<lengths.size()){settle();r.paid++;r.drain++;}
        r.stores=lengths.size();r.out=done;
        assert(done==literal.size()&&used==n&&count!=4&&(x&address)==primary&&r.lines==active);
        assert(materialized==truth);
        u crc=~0u;for(b c:materialized)crc=feed(crc,c);assert(~crc==expected);
        r.fold=room::consume(materialized);
        assert(r.paid==r.work+2+r.drain&&r.paid>=2*active+r.stores);
        return r;
    }
};
}
