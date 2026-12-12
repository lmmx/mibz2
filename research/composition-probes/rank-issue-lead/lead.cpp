// Conditional service schedule, with actual answers on the critical reads.
// Uses III's pinned, trusted scratch files. This is not a bzip2 input path.
#include "rebind.hpp"
#include <iomanip>
using namespace lead;

struct Clock {
    V<u> issue, retire, free;
    u finish = 0, pending = 0;
    Clock(const Delivery& d, const Demand& a, u k): issue(d.m), retire(d.m), free(d.m) {
        for (u i=0; i<d.m; ++i) {
            u next = i ? issue[i-1]+1 : 0;
            issue[i] = i<k ? next : std::max(next,issue[i-k]+d.ticks[i-k]);
            retire[i] = std::max(issue[i]+d.ticks[i],i ? retire[i-1]+1 : 0);
        }
        // Results may come back out of order. Only the ordered retirement
        // releases output stores. Pay pending stores first at every tick.
        u cursor=0, prev=0, left=0, slots=0;
        auto until = [&](u now) {
            assert(now>=prev);
            u paid = std::min(left,now-prev);
            left -= paid;
            slots += now-prev-paid;
            prev = now;
        };
        auto release = [&]() {
            until(retire[cursor]);
            left += a.bytes[cursor+1]-a.bytes[cursor];
            pending = std::max(pending,left);
            ++cursor;
        };
        for (u i=0; i<d.m; ++i) {
            while (cursor<d.m && retire[cursor]<=issue[i]) release();
            until(issue[i]);
            free[i] = slots;
            if (k==1) assert(free[i]==a.ready[i]);
        }
        while (cursor<d.m) release();
        finish = prev+left;
        assert(finish==slots+a.bytes.back());
    }
};

struct Bill {
    u lead=0, at=0;
    void due(u count,u free,u i) {
        if (count>free+lead) { lead=count-free; at=i; }
    }
};
struct Cover {
    Bill supply, eager, lazy;
    u lines=0, all=0, few=0, distinct=0, through=0;
    u ahead=0, where=0, early=0, early0=0;
    Cover(const Delivery& d, const Clock& t, u k) {
        Bytes seen(d.s.size(),0), sparse(seen), slot(d.n,0), occupied(d.n,0);
        for (u x:d.cursor) assert(!occupied[x]++);
        for (u i=0; i<d.m; ++i) {
            u line=d.cursor[i]/16;
            // The prefix, plus at most k-1 more native sources. This
            // includes the links for constructing the k starts from primary.
            while (through<std::min(d.m,i+k)) {
                u src=d.cursor[through++]/16;
                if (!sparse[src]) { sparse[src]=1; ++few; }
            }
            if (d.fresh[i]) {
                ++lines;
                // Every occupied slot on this line gets an answer. The
                // constituent native edges must be known for all of them.
                for (u j=16*line; j<std::min(d.n,16*line+16); ++j) {
                    if (!occupied[j]) continue;
                    u x=j;
                    for (u p=0; p<k; ++p) {
                        if (!slot[x]) { slot[x]=1; ++distinct; }
                        if (!seen[x/16]) { seen[x/16]=1; ++all; }
                        x=Link::get(d.s,x);
                    }
                }
                if (lines==std::min(d.active,512u)) { early=all; early0=few; }
            }
            assert(all>=few && few>=lines && few-lines<k);
            if (all-few>ahead) { ahead=all-few; where=i; }
            u a=t.free[i];
            supply.due(2*lines,a,i);
            eager.due(2*(lines+all),a,i);
            lazy.due(2*(lines+few),a,i);
        }
        assert(distinct==d.m && lines==d.active && all==lines && few==lines);
        if (k==1) assert(!ahead && eager.lead==lazy.lead && supply.lead==2);
    }
};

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
