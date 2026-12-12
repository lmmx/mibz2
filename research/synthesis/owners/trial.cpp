#include "place.hpp"
namespace own {
uint64_t tiny=0,full=0,declines=0,empty_edits=0;
struct Tally{u v=0,q=0,c=0,r=0,p=0,s=0,reps=0,groups=0,small=0,loss=0,roots=0,extra=0,peak=0,storage=0;uint64_t regs=0,ready=0,top=0,route=0;};
template<size_t W>bool test(const Seed&b,u steps,const Bytes*gold,int block,u k,u base_time=0){
    V<Level> layers;
    Tally a{};
    auto begin=Clock::now();
    auto pref=prefixes<W>(b);
    Net now=b.g;Pin p=b.mark;
    a.ready+=ns(begin);
    for(u i=0;i<steps;++i){
        auto t=Clock::now();
        Lift l(now,p);Stops z(l.h,l.pin);
        a.route+=ns(t);
        t=Clock::now();
        auto h=assign<W>(now,l,z,pref);
        a.ready+=ns(t);
        a.v+=h.old;a.q+=h.vertices;a.c+=h.copy.size();a.s+=h.shorts;
        a.p+=h.pass.size();a.r+=h.put.size();a.groups+=h.grouped;
        a.small+=h.private_short;a.loss+=h.small_loss;a.roots+=h.roots;
        a.peak=std::max(a.peak,h.maxgroup);a.regs+=h.registers;
        a.extra+=h.bytes.size();a.storage+=h.size();
        layers.push_back(std::move(h));
        bool fixed=now.mass==z.h.mass;
        now=std::move(z.h);p=z.pin;
        if(fixed)break;
    }
    Flat prog(b.final);
    auto t=Clock::now();
    if(!prog.layout(b,now,p,pref,layers))return false;
    a.top=ns(t);
    Bytes out;
    t=Clock::now();prog.fill<false>(out);auto fill=ns(t);
    if(gold)assert(*gold==out);
    prog.fill<true>(out);
    if(gold)assert(*gold==out);
    if(block>=0){
        std::cout<<block<<','<<k<<','<<b.k<<','<<steps<<','<<W<<','<<b.final<<','<<b.patches<<','<<b.splits<<','<<b.empty<<','<<b.probes<<','<<b.g.a.size()<<','<<b.data.size()<<','<<now.mass<<','<<now.a.size()<<','<<layers.size()<<','<<a.v<<','<<a.q<<','<<a.roots<<','<<a.s<<','<<a.c<<','<<a.p<<','<<a.r<<','<<a.groups<<','<<a.small<<','<<a.loss<<','<<a.peak<<','<<a.extra<<','<<a.regs<<','<<a.storage<<','<<prog.shorts<<','<<prog.repeats<<','<<prog.data.size()<<','<<prog.bytes.size()<<','<<prog.copy.size()<<','<<prog.copied<<','<<base_time<<','<<a.route<<','<<a.ready<<','<<a.top<<','<<fill<<'\n';
    }
    return true;
}
void suite(const Column&c,int block,u k,const Bytes*gold,bool single){
    auto t=Clock::now();Builder b(inputs(c));
    for(u i=0;i<k;++i)b.advance();
    auto plan=diag::project(c,diag::counts(c));
    if(plan.unfinished){assert(block<0&&!gold);return;}
    Seed s(c,b,plan);u time=ns(t);
    empty_edits+=s.empty;
    auto check=[&](bool ok){
        ++tiny;
        if(block>=0||single)assert(ok);
        if(ok){assert(single);++full;}
        else {assert(!single);++declines;}
    };
    check(test<0>(s,4,gold,block,k,time));
    check(test<16>(s,4,gold,block,k,time));
    if(block<0){
        check(test<2>(s,3,gold,-1,k));
        check(test<8>(s,1,gold,-1,k));
    }else{
        check(test<8>(s,4,gold,block,k,time));
        check(test<32>(s,4,gold,block,k,time));
    }
}
}
int main(int argc,char**argv){
    using namespace own;
    if(argc==1){
        auto visit=[](const Column&c){
            diag::Dense d(c);
            bool one=d.period==c.n;
            auto out=d.scalar(c.primary);
            for(u k:{0u,3u,8u})suite(c,-1,k,one&&out?&*out:nullptr,one);
        };
        diag::synthetic(visit);
        for(u j=0;j<=255;++j){
            std::vector<Byte>b={'Q','Z','Z','Z','Z',Byte(j),'!','!','!','!',0,'x'};
            visit(diag::encode(b));
        }
        std::cerr<<"cases "<<tiny<<" single "<<full<<" short "<<declines<<" base zero words "<<empty_edits<<'\n';
        return 0;
    }
    std::cout<<"block,k,used,steps,W,n,edits,splits,zero,probes,base,book,visits,top,levels,old,new,roots,short,shares,pass,groups,members,private,loss,maxgroup,groupbytes,regs,storage,fast,repeats,literals,bytes,copies,via,init_ns,route_ns,owner_ns,place_ns,eval_ns\n";
    std::cout.flush();
    int end=argc>2?std::stoi(argv[2]):431;
    for(int i=0;i<end;++i){
        auto path=diag::stem(argv[1],i);auto c=diag::read(path);
        Bytes gold=diag::file(path+".block");gold.erase(gold.begin(),gold.begin()+4);
        assert(diag::crc(gold)==c.crc);
        for(u k:{0,8,32})suite(c,i,k,&gold,true);
        std::cout.flush();
    }
    std::cerr<<"cases "<<tiny<<" single "<<full<<" short "<<declines<<" base zero words "<<empty_edits<<'\n';
}
