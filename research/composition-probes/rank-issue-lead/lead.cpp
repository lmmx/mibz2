#include "model.hpp"

// A fully supplied list, written in the available store slots. Verify
// every chronological result against the old answer AND the block CRC.
wide replay(const Delivery& d, const Demand& a, const Clock& t,
            const Link& link, u k, u start, const Demand::Trial& z) {
    V<Slot> live(d.s.size());
    Bytes ready(live.size(),0), taken(d.n,0), out;
    out.reserve(a.output.size());
    u placed=0, prev=256, count=0;
    u lanes[4]{};
    for (u i=0; i<k; ++i) lanes[i]=link.id[d.cursor[i%d.m]];
    for (u i=0; i<d.m; ++i) {
        u stop=std::min(start+t.free[i],2*d.active);
        while (placed<stop) {
            u line=z.order[placed/2], half=(placed%2)*8;
            assert(!ready[line]);
            std::memcpy(live[line].a+half,link.table[line].a+half,32);
            if (half) ready[line]=1;
            ++placed;
        }
        u original=d.cursor[i], x=lanes[i%k];
        assert(x<d.n && x==link.id[original] && x/16==original/16 && ready[x/16]);
        assert(!taken[x]++);
        auto& s=live[x/16];
        lanes[i%k]=s.a[x%16]&0x3fffffff;
        auto w=reorder::decode(s,x%16);
        auto old=reorder::decode(d.s[original/16],original%16);
        assert(w.d==old.d && w.high(w.d)==old.high(old.d));
        auto begin=out.size();
        for (u j=0; j<w.d; ++j) {
            auto v=b(w.word>>16);
            w.word<<=8;
            if (count==4) { out.insert(out.end(),v,b(prev)); count=0; prev=256; }
            else { out.push_back(v); count=v==prev?count+1:1; prev=v; }
        }
        assert(out.size()-begin==a.amount[i]);
    }
    assert(placed==2*d.active && out==a.output && count!=4);
    for (u j=0; j<k; ++j)
        assert(lanes[(d.m+j)%k]==link.id[d.cursor[j%d.m]]);
    u crc=~0u;
    for (auto v:out) crc=feed(crc,v);
    assert(~crc==d.expected);
    return room::consume(out);
}

int main(int argc,char** argv) {
    assert(argc==2);
    std::ifstream input(argv[1],std::ios::binary);
    Delivery d;
    Demand a;
    wide sum[5]{};
    std::cout<<"block\tk\tvisits\tlines\tbytes\thidden\tspill\tbroken\tmoved\tparts\tleft\tbranches\ttrials\tswap"
               "\tticks\tfinish\tpending\tlead\tlast\tdepth\tlabels\tgroups\torderbits\teager\tat\tlazy\tatlazy"
               "\tahead\twhere\tfirst512\tmin512\n"<<std::setprecision(14);
    for (u b0=0; b0<431; ++b0) {
        d.load(input,b0);
        d.charge(512,8);
        d.charge(4096,24);
        for (u k:{1,2,4}) {
            Link link;
            assert(link.bind(d,k)==0);
            if (k==1) assert(!link.moved && !link.broken && !link.left);
            a.derive(d,d.ticks);
            Clock t(d,a,k);
            Cover c(d,t,k);
            std::copy(t.free.begin(),t.free.end(),a.ready.begin());
            auto z=a.price(d,c.supply.lead);
            assert(!z.miss && z.need==c.supply.lead);
            sum[k]+=replay(d,a,t,link,k,c.supply.lead,z);
            std::cout<<b0<<'\t'<<k<<'\t'<<d.m<<'\t'<<d.active<<'\t'<<a.output.size()
                     <<'\t'<<link.hidden<<'\t'<<link.spill<<'\t'<<link.broken<<'\t'<<link.moved
                     <<'\t'<<link.group.size()<<'\t'<<link.left<<'\t'<<link.branches<<'\t'<<link.trials<<'\t'<<link.swapped
                     <<'\t'<<t.retire.back()<<'\t'<<t.finish<<'\t'<<t.pending<<'\t'<<c.supply.lead<<'\t'<<c.supply.at
                     <<'\t'<<z.prefix<<'\t'<<z.needed<<'\t'<<z.groups<<'\t'<<z.exact
                     <<'\t'<<c.eager.lead<<'\t'<<c.eager.at<<'\t'<<c.lazy.lead<<'\t'<<c.lazy.at
                     <<'\t'<<c.ahead<<'\t'<<c.where<<'\t'<<c.early<<'\t'<<c.early0<<'\n';
        }
    }
    assert(input.peek()==EOF);
    for (u k:{1,2,4}) assert(sum[k]*4==2207528678264994632ULL);
    std::cerr<<"All three powers agreed on every line, answer, tail, byte, block CRC and fold.\n";
}
