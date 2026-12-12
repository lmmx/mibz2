#include "room.hpp"
#include <chrono>
using namespace room;
using Clock=std::chrono::steady_clock;
wide ns(Clock::time_point t){return std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now()-t).count();}
struct Driver{
    Make make;Table table;Marked oracle;
    Bytes mask,output;
    std::ifstream order,marks;
    std::ofstream physical;
    Paths p;
    wide sum=0;
    void test(u i,const Block&z,const Lap&l){
        oracle.receive(order,marks,0);
        assert(oracle.raw==l.raw&&oracle.rank[0]==z.p);
        mask.resize(z.n);for(u j=0;j<z.n;j++)mask[j]=bool(oracle.d[j]);
        auto a=Clock::now();
        make.solve(z.l,z.p,mask,table);
        auto build=ns(a);u events=0;
        a=Clock::now();
        assert(table.emit(output,z.crc,events));
        auto emit=ns(a);a=Clock::now();
        sum+=consume(output);auto reader=ns(a);
        assert(output==l.decoded&&events==make.p.k);
        make.check(table);
        u dummy=0;
        assert(!table.emit(output,z.crc^1u,dummy));
        auto&c=p.kept;c.n=c.offers=0;c.rows.clear();c.lines=table.data.size();
        u at=0;
        for(u j=0;j<z.n;j++)if(mask[oracle.rank[j]]){
            assert(j>=at&&j-at<3);at=j+1;
            c.see(oracle.rank[j]>>4,true);
        }
        assert(z.n-at<3&&c.n==events);
        auto k=p.optimal(c,512),m=p.optimal(c,4096);
        auto work=4*c.n+8*k+24*m;
        auto&s=make.z;
        assert(s.before==oracle.k);
        // Save exact input to a late-only evaluator. The block checks
        // are ordinary bzip2 metadata. The stream delimiter coordinates
        // are read from the original file by the outer parser.
        u h[4]{i,z.n,table.start,z.crc};
        physical.write((const char*)h,sizeof(h));
        physical.write((const char*)table.data.data(),table.data.size()*sizeof(Line));
        assert(physical);
        std::cout<<i;
        for(auto x:{z.n,u(output.size()),s.before,s.sweeps,s.bad,s.changed,s.active,events,
            s.lines[0],s.lines[1],s.lines[2],s.lines[3],s.entries[0],s.entries[1],s.entries[2],s.entries[3],
            s.len[1],s.len[2],s.len[3],k,m,work})std::cout<<'\t'<<x;
        for(auto x:{table.size(),build,emit,reader})std::cout<<'\t'<<x;
        std::cout<<'\n';
    }
};
int main(int argc,char**argv){
    assert(argc==5);Driver d;
    d.order.open(argv[2],std::ios::binary);d.marks.open(argv[3],std::ios::binary);
    d.physical.open(argv[4],std::ios::binary);assert(d.physical&&d.order&&d.marks);
    std::cout<<"i\tn\tdecoded\tinitial\tsweeps\tbad\tadd\tactive\tk\tm\td\te\tp\tmk\tdk\tek\tpk\tone\ttwo\tthree\tm1\tm2\twork\tbytes\tbuild\temit\treader\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){d.test(i,z,l);});
    assert(d.sum*4==2207528678264994632ULL&&d.order.peek()==EOF&&d.marks.peek()==EOF);
    std::cerr<<"receiver and consumer "<<4*d.sum<<"\n";
}
