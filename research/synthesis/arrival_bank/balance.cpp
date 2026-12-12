#include "../pull/pull.hpp"
#include <sstream>
using namespace pull;
using U=uint32_t;
// Physical bank chosen once at opening. Only the assigned widths and
// currently completed target records are used to decide an opening.
struct Count{
    U slots[4]{},answers[4]{},names[4]{},turn=0;
    VI map;
    U logic=0;
    int strategy=0;
    U reserve(int a,int w){
        assert(U(a)==map.size());
        U pick=0;
        auto grade=[&](U i)->int64_t{
            int64_t cost;
            switch(strategy){
                case 0:cost=(i+4-turn%4)%4;break;
                case 1:cost=slots[i];break;
                case 2:cost=slots[i]+4*names[i];break;
                case 3:cost=slots[i]+4*answers[i];break;
                case 4:cost=std::max(slots[i]+w,4*(answers[i]+1));break;
                case 5:cost=slots[i]+8*names[i]+4*answers[i];break;
                case 6:cost=names[i];break;
                default:cost=0;
            }
            return cost+((slots[i]+w>65536)?100000000:0);
        };
        for(U k=1;k<4;k++)if(grade(k)<grade(pick))pick=k;
        names[pick]++;turn++;
        U begin=(pick<<16)+slots[pick];
        slots[pick]+=w;
        map.resize(map.size()+w,int(pick));
        return begin;
    }
    U emit(int y,int w){
        int b=map[y];assert(map[y+w-1]==b);
        return answers[b]++;
    }
};
struct Test{
    Count mode[7];
    Test(){for(int i=0;i<7;i++)mode[i].strategy=i;}
    void reserve(int a,int w){for(auto&c:mode)c.reserve(a,w);}
    void emit(int,int w,int y,const Bytes&){for(auto&c:mode)c.emit(y,w);}
    void request(int,int,const Bytes&){}
};
static std::string trial(const Column&c,int i){
    GraphInput a;a.load(c);
    Engine eng(a);Test t;
    auto raw=eng.run(t);eng.verify(c,raw);
    std::ostringstream os;
    for(auto&r:t.mode){
        U m=*std::max_element(r.slots,r.slots+4),d=*std::max_element(r.answers,r.answers+4);
        os<<i<<','<<r.strategy<<','<<c.n<<','<<eng.z.cuts<<','<<eng.z.writes<<','<<eng.z.closed<<','<<m<<','<<d<<'\n';
    }
    return os.str();
}
int main(int argc,char**argv){
    if(argc<2)return 2;
    std::cout<<"i,k,n,cuts,live,words,wide,answers\n";
    vector<std::string> rows(431);
    #pragma omp parallel for schedule(dynamic)
    for(int i=0;i<431;i++){
        rows[i]=trial(diag::read(diag::stem(argv[1],i)),i);
        if(i%50==0)std::cerr<<i<<'\n';
    }
    for(auto&s:rows)std::cout<<s;
}
