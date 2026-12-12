#include "condition.hpp"
#include "chain_read.hpp"
#include <fstream>
#include <chrono>
using namespace chains;
using namespace std;
using Clock=chrono::steady_clock;
uint64_t checks=0,turns=0;
u read32(istream&f){u x;f.read((char*)&x,4);assert(f);return x;}
uint64_t elapsed(Clock::time_point t){
    return chrono::duration_cast<chrono::nanoseconds>(Clock::now()-t).count();
}
Text restore(const Net&old,const Net&now,const Text&book,const V<u>&follow){
    Text x;
    for(auto&z:now.a){
        u id=z.old,remaining=z.len;
        x.at.push_back(x.lf.size());
        while(remaining){
            assert(id!=none);
            auto&e=old.a[id];assert(e.len<=remaining);remaining-=e.len;
            x.lf.insert(x.lf.end(),book.lf.begin()+book.at[id],book.lf.begin()+book.at[id+1]);
            id=follow[id];
        }
    }
    x.at.push_back(x.lf.size());
    return x;
}
void trial(const Builder&b,u block,u mark,const Bytes&truth){
    Net g(b);
    Text t(b,g);
    Link link(g);Pin at=pin(b,mark);
    if(at.at==none){
        Ready x(b);assert(x.decode(b,mark)==truth);
    }else assert(link.answer(g,t,at,b.n)==truth);
    u words=t.lf.size(),frozen=b.n-u(b.stats.back().weighted);
    uint64_t ledger=words+frozen+8*g.a.size();
    for(u i=1;i<=4;i++){
        auto then=Clock::now();
        Lift lift(g,at);
        auto lift_ns=elapsed(then);
        Link expanded(lift.h);
        for(u j=0;j<g.mass;j++){
            auto a=link.slots[j],c=expanded.slots[j];
            assert(c.next==a.next&&lift.h.a[c.label].old==a.label);
        }
        then=Clock::now();
        Plan p(lift.h,lift.pin);
        V<u> follow=lift.fold(p);
        auto&h=p.h;
        auto cost=elapsed(then);
        Link next(h);expanded.check(p,next,lift.pin);
        then=Clock::now();lift.discard(h);cost+=elapsed(then);
        then=Clock::now();
        Text w=restore(g,h,t,follow);
        auto spell=elapsed(then);
        if(p.pin.at!=none)assert(next.answer(h,w,p.pin,b.n)==truth);
        checks++;turns+=g.mass;
        auto x=p.bill;
        u total=0,chunks=0;
        V<uint64_t> alias;
        for(auto&e:h.a){
            total+=e.len*e.width;chunks+=((e.len+31)/32)*e.width;
            alias.push_back((uint64_t(e.old)<<32)+e.len);
        }
        sort(alias.begin(),alias.end());alias.erase(unique(alias.begin(),alias.end()),alias.end());
        uint64_t dedup=0;
        for(auto q:alias)dedup+=u(q);
        assert(total+frozen==b.n);
        ledger+=8*h.a.size();
        auto memory=g.bytes()+lift.h.bytes()+max(lift.extra,x.memory+h.bytes()+4*follow.size()+4*lift.site.size());
        if(block)cout<<block<<'\t'<<b.n<<'\t'<<b.k<<'\t'<<i<<'\t'<<b.g.mass<<'\t'<<b.stats.back().runs<<'\t'<<lift.h.v.size()<<'\t'<<lift.h.a.size()<<'\t'<<lift.h.r.size()<<'\t'<<h.v.size()<<'\t'<<h.a.size()<<'\t'<<h.r.size()<<'\t'<<h.mass<<'\t'<<x.tax<<'\t'<<x.cycles<<'\t'<<x.bands<<'\t'<<x.eruns<<'\t'<<x.switches<<'\t'<<x.slices<<'\t'<<x.tree_peak<<'\t'<<x.width_peak<<'\t'<<x.searches<<'\t'<<memory<<'\t'<<w.lf.size()<<'\t'<<chunks<<'\t'<<ledger+8*h.mass<<'\t'<<alias.size()<<'\t'<<dedup<<'\t'<<lift_ns<<'\t'<<cost<<'\t'<<spell<<'\n';
        if(h.mass==g.mass)break;
        g=move(h);at=p.pin;t=move(w);link=move(next);
    }
}
void tiny(u sigma,u end){
    for(u n=1,max=sigma;n<=end;n++,max*=sigma)for(u value=0;value<max;value++){
        V<u> input;u x=value;
        for(u i=0;i<n;i++){
            byte_t a=x%sigma;x/=sigma;
            if(input.size()&&byte_t(input.back())==a)input.back()+=256;
            else input.push_back(256+a);
        }
        Truth t(input,false);Builder b(input);
        for(u k:{0,1,4,8}){
            while(b.k<k)b.advance();
            for(u p=0;p<n;p++)trial(b,0,p,t.answer(p));
        }
    }
}
int main(int argc,char**argv){
    tiny(2,10);tiny(3,7);
    cerr<<checks<<" marked rounds, "<<turns<<" lifted slots tiny\n";
    if(argc==1)return 0;
    assert(argc==3||argc==4);
    ifstream in(argv[1],ios::binary),raw(argv[2],ios::binary);assert(in&&raw);
    u block=0;checks=turns=0;
    cout<<"block\tn\tk\tstep\tm0\tr0\tcond_v\tcond_a\tcond_r\tv\tarcs\truns\tm\ttax\tcycles\tbands\teruns\tswitches\tslices\tpeak\tstack\tsearch\tmemory\tspell\tchunks\tledger\tseqs\tdedup\tlift_ns\tbuild_ns\tspell_ns\n";
    while(in.peek()!=EOF){
        ++block;u r=read32(in);
        V<u>input(r);in.read((char*)input.data(),4*r);assert(in);
        Builder b(input);u mark=read32(raw);
        Bytes ref(b.n);raw.read((char*)ref.data(),b.n);assert(raw);
        for(u k:{0,4,8,16,32}){
            while(b.k<k)b.advance();
            trial(b,block,mark,ref);
        }
        if(argc==4&&block==u(atoi(argv[3])))break;
    }
    if(argc==3)assert(block==431&&raw.peek()==EOF);
    cerr<<block<<" real blocks, "<<checks<<" marked rounds, "<<turns<<" lifted slots checked\n";
}
