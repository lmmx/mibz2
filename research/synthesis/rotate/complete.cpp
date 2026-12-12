#define VARIABLE
#include "authority.hpp"
using namespace policy;
namespace {
struct RotationResult{
    wide sum=0;
    u moved=0,broken=0,issues=0,trials=0,swapped=0,preamble=0;
    void verify(const Delivery &d,const Demand &a,const Layout &l,const B&s,u method,
            const A &h,u index){
        Link link;
        auto target=rotor::owner(s);
        u err=link.bind(d,target);
        if(err){
            std::cerr<<"cannot bind "<<index<<" mode "<<method<<" remaining "<<err<<'\n';
            issues++;
            return;
        }
        broken+=link.broken;moved+=link.moved;trials+=link.trials;swapped+=link.swapped;
        // Target-side switch observation. Its names may move inside their lines.
        B names(d.n);
        A rank(d.s.size());
        for(u i=0;i<d.m;i++){
            names[link.id[d.cursor[(i+1)%d.m]]]=s[i];
            rank[d.cursor[i]/16]=l.q[i];
        }
        Bytes out,hit(d.s.size(),0);
        out.reserve(a.output.size());
        u last=256,reps=0;
        u head=link.id[d.cursor[0]],pending=link.id[d.cursor[(rotor::first(s)+1)%d.m]];
        preamble+=s[0]==0;
        u x=head,y=pending,seen=0;
        for(u i=0;i<d.m;i++){
            u real=d.cursor[i];
            assert(x==link.id[real]&&x/16==real/16);
            u q=rank[x/16];
            seen=std::max(seen,q);
            bool enter=hit[x/16]++==0;
            assert(enter==bool(d.fresh[i]));
            // Select before reading the pointer on these policies.
            bool swap=method==8?enter:method==4?(h[q]==l.f||h[q]>seen):
                method==9?(x&16)==0:s[i];
            assert(swap==bool(s[i]));
            auto &slot=link.table[x/16];
            u z=slot.a[x%16]&0x3fffffff;
            assert(swap==bool(names[z]));
            auto w=reorder::decode(slot,x%16);
            auto truth=reorder::decode(d.s[real/16],real%16);
            assert(w.d==truth.d&&w.high(w.d)==truth.high(truth.d));
            for(u j=0;j<w.d;j++){
                auto v=b(w.word>>16);w.word<<=8;
                if(reps==4){out.insert(out.end(),v,b(last));reps=0;last=256;}
                else{out.push_back(v);reps=v==last?reps+1:1;last=v;}
            }
            if(swap){x=y;y=z;}else x=z;
        }
        assert(x==head&&y==pending&&out==a.output&&reps!=4);
        u crc=~0u;
        for(auto v:out)crc=feed(crc,v);
        assert(~crc==d.expected);
        sum+=room::consume(out);
    }
};
}
int main(int argc,char**argv){
    if(argc!=2)return 2;
    std::ifstream input(argv[1],std::ios::binary);
    Delivery d;Demand a;RotationResult stats[10];
    for(u i=0;i<431;i++){
        d.load(input,i);d.charge(512,8);d.charge(4096,24);
        a.derive(d,d.ticks);Layout l(d);
        Clock sq(d,a,2);Cover cov(d,sq,2);u lead=cov.lazy.lead;
        for(u k=1;k<l.f;k++)if(4*k+2>lead+sq.free[d.first[k-1]])lead=4*k+2-sq.free[d.first[k-1]];
        auto h=l.limits(d,sq.free,lead);
        B parity(d.m);for(u j=0;j<d.m;j++)parity[j]=!(d.cursor[j]&16);
        stats[4].verify(d,a,l,rotor::recent(l.q,h),4,h,i);
        stats[5].verify(d,a,l,rotor::greatest(l.q,h),5,h,i);
        stats[8].verify(d,a,l,d.fresh,8,h,i);
        stats[9].verify(d,a,l,parity,9,h,i);
        if(i%50==0)std::cerr<<i<<'\n';
    }
    for(int i:{4,5,8,9}){
        auto &x=stats[i];
        if(!x.issues)assert(x.sum*4==2207528678264994632ULL);
        std::cout<<i<<" broken "<<x.broken<<" moved "<<x.moved<<" other_digits "<<x.trials
          <<" swapped "<<x.swapped<<" unresolved "<<x.issues<<" first_native "<<x.preamble<<" fold "<<x.sum*4<<'\n';
    }
}
