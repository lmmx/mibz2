#pragma once
#include "order.hpp"
namespace provisional{
struct Choice {
    char tag;
    u width,cut;
    bool guard=true,refill=false;
    // extra = 1 tries the other positions in a revisited half,
    // 2 uses the available reserve, 3 spends the whole current slack.
    u extra=0;
};
struct Run{
    const Given&g;
    Choice policy;
    V<Slot> src,dst;
    Bytes available,installed;
    V<u> have;
    Bill bill;
    u native=0,lines=0,patch=0,bytes=0,holes=0,inflight=0,peak=0,near=0;
    u partial=0,firsthard=0,chard=0,upgrades=0,purchased=0,longest=0;
    u noreal=0,viol=0,last=0,firstsafe=0,safe=0,after=0;
    u hardplus=0,stop=0,excess_seen=0;
    I reserve=0,debt=0;
    wide fold=0;
    Run(const Given&source,Choice p):
        g(source),policy(p),src(g.blank.size()),dst(src.size()),
        available(src.size()),installed(src.size()),have(src.size()){}
    void deposit(u l){
        if(!available[l]){available[l]=1;src[l]=g.d.s[l];native++;}
    }
    u resolve(u pos,bool demand){
        u x=g.owner[pos];
        assert(x!=~0u);
        for(u j=0;j<g.power;j++){
            if(demand)deposit(x/16);
            else if(!available[x/16])return mask;
            x=Link::get(src,x);assert(x<g.d.n);
        }
        return g.z.id[x];
    }
    u guard()const{
        switch(policy.extra){
            case 4:return excess_seen;
            case 5:return 64;
            case 6:return 0;
            default:return g.extras;
        }
    }
    void visit(u i,u y){
        u l=y/16,j=y%16,prior=lines;
        bool first=!installed[l];
        if(first){installed[l]=1;lines++;}
        else if(have[l]&bit(j)&&policy.tag!='D')return;
        const auto&f=g.forms[g.form[l]];
        bool ordered=f.count;
        u w=(ordered&&policy.guard)||(policy.cut&&lines>policy.cut&&first)?16:policy.width;
        u full=bit(g.k[l])-1,rest=full&~have[l];
        u local=(bit(w)-1)<<(j/w*w),half=255u<<(j&8);
        u now=local&rest;
        if(!now)return;
        Slot target=first?g.blank[l]:dst[l];
        auto set=[&](u r,bool need){
            u v=resolve(16*l+r,need);
            if(v!=mask){
                auto &x=target.a[r];
                x=(x&~mask)|v;
                have[l]|=bit(r);rest^=bit(r);
            }
        };
        auto fill=[&](u range,bool need){
            range&=rest;while(range)set(take(range),need);
        };
        if(!first&&policy.extra==1)now=half&rest;
        fill(now,true);
        if(policy.extra>=2){
            assert(g.power==2);
            // At a site with a missing field the source is already available.
            auto next=Link::get(src,g.owner[y]);
            u ahead=lines+!installed[next/16];
            // Hold one store per future patch. The same test can use the
            // actually observed balance as a speculative alternative.
            I funds=I(bill.lead)+reserve-4*I(prior)-17-6-I(guard());
            I owe=I(2*(native-ahead)+patch+!first)-I(i);
            I spend=funds-owe;
            if(prior<512)spend=0;
            if(policy.extra==3&&prior>=512)
                spend=I(bill.lead+g.t.free[i])-I(2*(lines+native)+patch+!first);
            u area=(first?full:half)&rest;
            u before=native;
            if(spend>=2){
                while(area&&spend>=2){
                    u r=take(area);
                    u v=Link::get(src,g.owner[16*l+r]);
                    if(!available[v/16]){deposit(v/16);spend-=2;}
                }
                purchased+=native-before;
                upgrades+=native>before;
            }
        }
        if(first)fill(rest,false);
        else if(policy.refill)fill((ordered?full:half)&rest,false);
        if(ordered)f.fill(target,have[l]);
        assert((have[l]&bit(j))&&f.good(target));
        if(first){
            dst[l]=target;
            holes+=std::popcount(rest);inflight+=std::popcount(rest);peak=max(peak,inflight);
            if(rest){partial++;last=lines;firsthard+=ordered;}
        }else{
            u cnt=0;
            if(ordered){
                u more=0;
                for(u m=0;m<g.k[l];m++)if(dst[l].a[m]!=target.a[m]){
                    if(!(have[l]&bit(m)))more++;
                }
                noreal+=more;
                auto op=steps(f,dst[l],target);
                op.apply(f,dst[l],target);
                cnt=op.n;bytes+=32*cnt;chard+=cnt;
                longest=max(longest,cnt);
                hardplus+=cnt?cnt-1:0;
            }else{
                u units=(policy.refill||policy.extra)?8:w;
                assert(units<=8);
                u begin=j/units*units;
                std::memcpy(dst[l].a+begin,target.a+begin,units*4);
                assert(!std::memcmp(&dst[l],&target,64));
                cnt=1;bytes+=units*4;
            }
            patch+=cnt;
        }
    }
    void run(bool check){
        const auto&d=g.d;
        u reg[4]{},prev=256,count=0;
        Bytes out;
        out.reserve(g.a.output.size());
        for(u j=0;j<g.power;j++)reg[j]=g.z.id[d.cursor[j%d.m]];
        u forward=0;
        for(u i=0;i<d.m;i++){
            auto&x=reg[i%g.power];
            assert(x==g.z.id[d.cursor[i]]);
            u l=x/16,start=std::popcount(have[l]),older=lines,paid=patch;
            visit(i,x);
            if(lines==older){
                u newvals=std::popcount(have[l])-start;
                assert(inflight>=newvals);inflight-=newvals;
            }
            auto &s=dst[l];u next=s.a[x%16]&mask;
            assert(next==Link::get(g.z.table,x));
            if(g.power==2){
                I k=I(i)+reserve-17-I(g.extras);
                assert(I(g.t.free[i])>=k);
                u y=Link::get(src,g.owner[x]);
                u ahead=lines+!installed[y/16];
                assert(native>=ahead);
                I p=I(2*(native-ahead)+patch)-I(i);
                I gain=I(bill.lead)+reserve-4*I(older)-17-I(g.extras)-6;
                if(i&&p>debt&&policy.extra==0&&!policy.cut&&policy.width==1&&!policy.guard)assert(paid+1<patch);
                debt=p;
                if(policy.extra>=2&&older>=512&&p<=gain){
                    if(!safe)firstsafe=lines;
                    safe=1;
                }
                if(safe&&p>gain){viol++;safe=0;}
                if(g.a.bytes[i+1]>i+1)excess_seen=max(excess_seen,g.a.bytes[i+1]-i-1);
                reserve+=d.ticks[i]/2-2;
            }
            u owed=2*(native+lines)+patch;
            u low=bill.lead;
            bill.due(owed,g.t.free[i],i);
            if(bill.lead>low)near=patch;
            if(lines>4096)after+=patch-paid;
            if(!stop&&g.t.free[i]+bill.lead>=4*d.active+patch+inflight)stop=lines;
            if(check){
                auto w=reorder::decode(s,x%16);
                auto z=reorder::decode(g.z.table[l],x%16);
                assert(w.d==z.d&&w.high(w.d)==z.high(z.d));
                for(u j=0;j<w.d;j++){
                    b c=w.word>>16;w.word<<=8;
                    if(count==4){out.insert(out.end(),c,b(prev));count=0;prev=256;}
                    else{count=prev==c?count+1:1;prev=c;out.push_back(c);}
                }
            }
            ++forward;
            x=next;
        }
        assert(lines==d.active&&native==d.active&&!inflight&&forward==d.m);
        for(u j=0;j<g.power;j++)assert(reg[(d.m+j)%g.power]==g.z.id[d.cursor[j%d.m]]);
        for(u i:d.first){
            u l=d.cursor[i]>>4;
            assert(!std::memcmp(&dst[l],&g.z.table[l],64));
        }
        if(check){
            assert(out==g.a.output&&count!=4);
            u crc=~0u;
            for(u v:out)crc=feed(crc,v);
            assert(~crc==d.expected);fold=room::consume(out);
        }
    }
};
} // namespace provisional
