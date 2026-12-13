// Use the same measured evaluator with the alternative producer.
#define BUILD_FROM_RANKS
#include "rotate.cpp"
#include "producer.hpp"

struct Trial {
    Job check;
    Builder builder;
    Marked given;
    Census ledger;
    Bytes initial, mask;
    std::ifstream phase, marks, order, program;
    explicit Trial(const std::string& root)
        : phase(root+"phase.bin"), marks(root+"masks.bin"),
          order(root+"phase.bin"), program(root+"room.bin") {
        assert(phase && marks && order && program);
    }

    template <u K> void test(const Block& z, u r, u pos) {
        mask=initial;
        auto& t=check.t;
        auto& p=builder.p;
        Ticks a=Ticks::now();
        builder.setup(z.l,z.p,mask);
        Ticks bld=Ticks::now();
        auto seeds=builder.write<K>(z.p,t);
        u count=p.k;
        Ticks wr=Ticks::now();
        auto out=raw<K>(t.data.data(),u(t.data.size()),seeds,count,check.scratch.data());
        Ticks last=Ticks::now();
        assert(out.bytes==z.n && count==check.count && check.scratch.back()==0x65);
        assert(t.raw==check.original.raw && t.start==check.original.start);
        assert(std::equal(given.raw.begin(),given.raw.end(),check.scratch.begin()));
        returned<K>(out.x,seeds,count);
        Lanes<K> lane=seeds;
        for (u i=0; i<count; ++i) {
            u j=i%K, x=lane[j];
            assert(x==check.order[i]);
            u word=cell(t,x), old=cell(check.original,x);
            assert(!((word^old)&~address));
            assert((word&address)==check.order[(i+K)%count]);
            assert(t.data[x>>4].read(x&15,word)==check.original.data[x>>4].read(x&15,old));
            lane[j]=word&address;
        }
        assert(lane==out.x);
        if constexpr (K==1) {
            assert(t.data.size()==check.original.data.size());
            assert(!std::memcmp(t.data.data(),check.original.data.data(),64*t.data.size()));
        }
        if (!r) return;
        std::cout<<check.idx<<'\t'<<count<<'\t'<<r<<'\t'<<pos<<'\t'<<K;
        for (auto v:{bld-a,wr-bld,last-wr,last-bld,last-a}) v.write();
        std::cout<<'\n';
    }

    void run(u idx, const Block& z, const Lap& l) {
        check.load(program,order,idx,ledger);
        given.receive(phase,marks,0);
        assert(check.expected==l.decoded && check.crc==z.crc);
        assert(given.raw==l.raw && given.rank[0]==z.p);
        initial.resize(z.n);
        for (u i=0; i<z.n; ++i) initial[i]=bool(given.d[i]);
        constexpr u perms[6][3]={{1,2,4},{4,2,1},{2,4,1},{1,4,2},{4,1,2},{2,1,4}};
        for (u r=0; r<=6; ++r) for (u j=0; j<3; ++j) {
            switch (perms[r?r-1:0][j]) {
                case 1: test<1>(z,r,j); break;
                case 2: test<2>(z,r,j); break;
                case 4: test<4>(z,r,j); break;
            }
        }
    }
    void end() {
        assert(phase.peek()==EOF && order.peek()==EOF);
        assert(marks.peek()==EOF && program.peek()==EOF);
        ledger.report();
    }
};

int main(int argc, char** argv) {
    assert(argc==3);
    Trial trial(argv[2]);
    std::cout<<"block\tcount\tround\tposition\tk";
    for (auto name:{"setup","write","raw","tail","total"})
        std::cout<<"\t"<<name<<"_ns\t"<<name<<"_cpu_ns";
    std::cout<<"\n";
    each(argv[1],[&](u i,const Block& z,const Lap& l,const Bytes&){trial.run(i,z,l);});
    trial.end();
}
