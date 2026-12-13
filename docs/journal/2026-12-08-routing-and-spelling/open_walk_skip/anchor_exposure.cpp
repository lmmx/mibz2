// Fixed-width choices only. The paired attribution is an offline observer.
// No event, cache request or scheduling decision consumes that attribution.
#define SCALE_LIBRARY
#include "lane_scale.cpp"
#include <map>

using I=long long;
enum Phase { START, FULL_BATCH, DRAIN };
struct Totals {
    // bucket 0=start, 1=first successful batch of run, 2=steady
    I h[3][A+1][A+1]{};
};

// Each emitting batch is labeled with the other run's phases for the
// same ranks. Cache service remains exactly as in that run.
struct Pair {
    struct Row { int batch=-1; bool miss=false; };
    struct Batch { int active,tail=0,tailMiss=0,otherMiss=0; bool start; };
    using Histogram=std::map<array<int,6>,I>;
    struct Arm { vector<Row> rows; vector<Batch> batches; };
    array<Arm,2> arms;
    explicit Pair(int m) {
        for (auto& a:arms) a.rows.resize(m);
    }
    void finish(Histogram& histogram) {
        for (int j=0; j<2; ++j) {
            auto& a=arms[j];
            auto& b=arms[1-j];
            int k=j ? 8:4, opposite=j ? 4:8;
            for (size_t x=0; x<a.rows.size(); ++x) {
                auto r=a.rows[x];
                auto& u=a.batches.at(r.batch);
                auto& v=b.batches.at(b.rows[x].batch);
                assert(u.start==v.start);
                if (!v.start && v.active<opposite) {
                    ++u.tail;
                    u.tailMiss+=r.miss;
                } else u.otherMiss+=r.miss;
            }
            for (auto u:a.batches)
                ++histogram[{k,int(u.start),u.active,u.tail,u.tailMiss,u.otherMiss}];
        }
    }
};

struct Trial : Scale {
    Totals& totals;
    Pair& pair;
    int visits[3]{}, waves4[3]{}, waves8[3]{}, batches[3]{};
    Trial(const Graph& g,int k,int n,Bank& all,Bank& solo,Totals& t,Pair& pair)
        : Scale(g,k,all,solo,n), totals(t), pair(pair) {}
    void observe(int k,const Charge* h,bool start,bool first,int offset) override {
        int phase=start ? START : k==width ? FULL_BATCH : DRAIN;
        int misses=0;
        for (int j=0; j<k; ++j) misses+=h[j].mixed;
        if (anchor.size()==16 && (width==4 || width==8)) {
            auto& a=pair.arms[width==8];
            for (int j=0; j<k; ++j) {
                auto& r=a.rows[lanes[offset+j].x];
                assert(r.batch<0);
                r={int(a.batches.size()),h[j].mixed};
            }
            a.batches.push_back({k,0,0,0,start});
        }
        ++totals.h[start ? 0 : first ? 1 : 2][k][misses];
        visits[phase]+=k;
        ++batches[phase];
        waves4[phase]+=(misses+3)/4;
        waves8[phase]+=(misses+7)/8;
    }
    void receipt(int b,const Column& col) {
        assert(visits[0]==int(anchor.size()) && visits[1]==busy);
        assert(visits[0]+visits[1]+visits[2]==g.m);
        assert(tails<int(anchor.size())*slab && next==int(anchor.size()));
        int total=c.edge+c.word+wm+am+map_m;
        std::cout<<b<<','<<col.crc<<','<<width<<','<<anchor.size()<<','<<col.n<<','<<g.m
                 <<','<<decoded<<','<<controls<<','<<chunks<<','<<tails<<','<<slices
                 <<','<<tiny<<','<<short16<<','<<(g.m+15)/16<<','<<edges.edge<<','<<solo_misses
                 <<','<<c.edge<<','<<visit_misses<<','<<c.word<<','<<wm<<','<<am<<','<<map_m
                 <<','<<cold<<','<<total<<','<<longest<<','<<busy;
        for (int j=0; j<3; ++j)
            std::cout<<','<<visits[j]<<','<<batches[j]<<','<<waves4[j]<<','<<waves8[j];
        std::cout<<'\n';
    }
};

int main(int argc,char** argv) {
    if (argc<4) return 2;
    std::ofstream h(argv[1]), paired(argv[2]);
    h<<"k,anchors,kind,active,misses,batches\n";
    paired<<"k,start,active,opposite_tail,miss_at_tail,miss_else,batches\n";
    std::cout<<"block,crc,k,anchors,n,m,decoded,control,chunks,tails,slices,tiny,short16,cold,solo,"
               "solo_visit,edge,visit,dict,write,assemble,map,all_cold,total,longest,busy";
    const char* names[]={"start","full","tail"};
    for (auto s:names) for (auto suffix:{"_visits","_batches","_p4","_p8"})
        std::cout<<','<<s<<suffix;
    std::cout<<'\n';
    Pair::Histogram cross;
    constexpr int widths[]={8,4,16,4,4}, counts[]={16,16,16,32,64};
    array<Totals,5> totals{};
    int blocks=0;
    for (int i=3; i<argc; ++i) {
        std::ifstream src(argv[i],std::ios::binary);
        if (!src) throw std::runtime_error(argv[i]);
        vector<Byte> data((std::istreambuf_iterator<char>(src)),{});
        Reader in{data,0};
        std::uint64_t win=0;
        while (in.bit+48<data.size()*8) {
            win=((win<<1)|in.read(1))&0xffffffffffffULL;
            if (win!=0x314159265359ULL) continue;
            Column c;
            try { c=unpack(in); } catch (Incomplete&) { break; }
            win=0;
            if (c.n<65536) continue;
            int expected=int(checked_bytes(c));
            Graph g(c);
            ++blocks;
            Pair pair(g.m);
            for (int i=0; i<5; ++i) {
                Bank all,solo;
                Trial t(g,widths[i],counts[i],all,solo,totals[i],pair);
                t.walk();
                t.assemble(c,expected);
                t.receipt(blocks,c);
            }
            pair.finish(cross);
        }
    }
    const char* kinds[]={"start","first","steady"};
    for (int i=0; i<5; ++i) for (int j=0; j<3; ++j)
        for (int k=1; k<=widths[i]; ++k) for (int m=0; m<=k; ++m)
            if (auto n=totals[i].h[j][k][m])
                h<<widths[i]<<','<<counts[i]<<','<<kinds[j]<<','<<k<<','<<m<<','<<n<<'\n';
    for (auto& kv:cross) {
        for (int field:kv.first) paired<<field<<',';
        paired<<kv.second<<'\n';
    }
    return !blocks || !h || !paired || !std::cout;
}
