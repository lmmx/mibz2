#include "writer.hpp"
#include <time.h>

wide stamp(clockid_t which) {
    timespec t{};
    assert(!clock_gettime(which,&t));
    return wide(t.tv_sec)*1000000000+t.tv_nsec;
}
void bill(const Delivery& d, Demand& a, u block, u k, u mode, std::ostream& out) {
    u avail=0;
    a.bytes[0]=0;
    for (u i=0; i<d.m; ++i) {
        u n=a.amount[i], charge=n/32+std::popcount(n%32);
        if (mode==Overlap && n && n<=3) charge=1;
        if (mode==Carry) {
            avail+=n;
            charge=avail/8;
            avail%=8;
            if (i+1==d.m) charge+=std::popcount(avail);
        }
        a.bytes[i+1]=a.bytes[i]+charge;
    }
    // Clock checks III's published free slots on k=1. For alternative
    // writes compute the corresponding serial reference independently.
    if (k==1 && mode!=Narrow) {
        u t=0, busy=0;
        for (u i=0; i<d.m; ++i) {
            a.ready[i]=t-(i ? a.bytes[i-1] : 0)+busy;
            u step=d.ticks[i];
            busy+=i ? a.bytes[i]-a.bytes[i-1] : 0;
            busy-=std::min(step,busy);
            t+=step;
        }
    }
    Clock timer(d,a,k);
    Cover c(d,timer,k);
    out<<block<<'\t'<<k<<'\t'<<mode<<'\t'<<d.m<<'\t'<<a.bytes.back()
       <<'\t'<<timer.finish<<'\t'<<timer.pending<<'\t'<<c.supply.lead
       <<'\t'<<c.lazy.lead<<'\t'<<c.eager.lead<<'\n';
}

template<u K>
void run(u block, const Delivery& d, const Link& link, const Bytes& expected,
         Bytes& buffer, std::ostream& out) {
    Starts<K> seed{};
    for (u j=0; j<K; ++j) seed[j]=link.id[d.cursor[j%d.m]];
    int methods[3]{0,1,2};
    u order=0;
    auto record=[&](int m,int seq) {
        auto x=seed;
        std::fill(buffer.begin(),buffer.end(),0xad);
        u n=0;
        auto wall=stamp(CLOCK_MONOTONIC);
        auto cpu=stamp(CLOCK_THREAD_CPUTIME_ID);
        if (m==0) n=deliver<K,Narrow>(link.table.data(),d.m,x,buffer.data());
        else if (m==1) n=deliver<K,Overlap>(link.table.data(),d.m,x,buffer.data());
        else n=deliver<K,Carry>(link.table.data(),d.m,x,buffer.data());
        cpu=stamp(CLOCK_THREAD_CPUTIME_ID)-cpu;
        wall=stamp(CLOCK_MONOTONIC)-wall;
        assert(n==expected.size() && std::equal(expected.begin(),expected.end(),buffer.begin()));
        auto pad=m==1 ? 3 : 0;
        for (u i=n+pad; i<buffer.size(); ++i) assert(buffer[i]==0xad);
        for (u j=0; j<K; ++j) assert(x[(d.m+j)%K]==seed[j]);
        out<<block<<'\t'<<K<<'\t'<<order<<'\t'<<seq<<'\t'<<m<<'\t'<<n<<'\t'<<cpu<<'\t'<<wall<<'\n';
    };
    for (u i=0; i<3; ++i) record(i,i);
    do {
        ++order;
        for (u i=0; i<3; ++i) record(methods[i],i);
    } while (std::next_permutation(methods,methods+3));
    assert(order==6);
}

int main(int argc,char** argv) {
    assert(argc==4);
    std::ifstream input(argv[1],std::ios::binary), reference(argv[2],std::ios::binary);
    std::ofstream costs(argv[3]);
    assert(input && reference && costs);
    Delivery d;
    Demand a;
    Bytes expected, buffer;
    wide sum=0;
    costs<<"block\tk\tmode\tvisits\tstores\tfinish\tpending\tlead\tlazy\teager\n";
    std::cout<<"block\tk\tround\tposition\tmode\tbytes\tcpu_ns\twall_ns\n";
    for (u i=0; i<431; ++i) {
        d.load(input,i);
        d.charge(512,8); d.charge(4096,24);
        a.derive(d,d.ticks);
        expected.resize(a.output.size());
        reference.read(reinterpret_cast<char*>(expected.data()),expected.size());
        assert(reference && expected==a.output);
        sum+=room::consume(expected);
        buffer.resize(expected.size()+67);
        for (u pos=0; pos<3; ++pos) {
            u k=1u<<((i+pos)%3);
            Link link;
            assert(!link.bind(d,k));
            if (k==1) run<1>(i,d,link,expected,buffer,std::cout);
            if (k==2) run<2>(i,d,link,expected,buffer,std::cout);
            if (k==4) run<4>(i,d,link,expected,buffer,std::cout);
            for (u mode=0; mode<3; ++mode) bill(d,a,i,k,mode,costs);
        }
        if (!(i%25)) std::cerr<<"block "<<i<<" checked\n";
    }
    assert(input.peek()==EOF && reference.peek()==EOF);
    assert(sum*4==2207528678264994632ULL && costs && std::cout);
    std::cerr<<"All 27,153 traversals agree with bzip2.\n";
}
