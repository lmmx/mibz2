#include "pack.hpp"
#include <chrono>
#include <memory>
#include <random>
#ifdef BILL
#include <valgrind/callgrind.h>
#endif
using namespace cyl;
using std::cout;
struct Input {
    vector<Block> list;
    Bytes output=Bytes(910000);
    Input(const string& dir) {
        for(int i=0;i<431;i++)list.emplace_back(dir,i);
    }
};
template<int b,int k,Policy p> struct Arm {
    std::unique_ptr<Decoder<b,k,p>> decoder=std::make_unique<Decoder<b,k,p>>();
    string name=std::to_string(b)+"-"+std::to_string(k)+"-"+std::to_string(p);
    void check(Input& in) {
        for(auto& x:in.list) {
            auto r=decoder->template run<true>(x,in.output.data());
            if(r.first!=x.pos.back()||r.second!=int(x.code.size())||
               !std::equal(x.code.begin(),x.code.end(),in.output.begin())) throw std::runtime_error(name);
        }
        auto f=decoder->f;
        cout<<"census,"<<name<<","<<f.groups<<","<<f.steps<<","<<f.tail<<","<<f.slow<<","<<f.additions<<","<<f.bits<<","<<f.builds<<","<<f.slots<<","<<f.extra<<"\n";
    }
    __attribute__((noinline)) U run(Input& in) {
        U hash=0;
        for(auto& x:in.list){
            auto r=decoder->template run<false>(x,in.output.data());
            asm volatile("" : : "r"(in.output.data()) : "memory");
            hash=hash*12345+r.first+r.second+in.output[r.second/2];
        }
        return hash;
    }
};
using Clock=std::chrono::steady_clock;
template<class...Ts> void price(Input& x,int n,int id,Ts...arm) {
    (arm.check(x),...);
    vector<int> order(sizeof...(arm));std::iota(order.begin(),order.end(),0);
    std::mt19937 rng(452195);
    for(int r=0;r<n;r++) {
        std::shuffle(order.begin(),order.end(),rng);
        U sum=0;
        for(int i:order) {
            int j=0;
            auto run=[&](auto& a) {
                if(i!=j++||(id>=0&&i!=id))return;
                auto start=Clock::now();
#ifdef BILL
                CALLGRIND_TOGGLE_COLLECT;
#endif
                U v=a.run(x);
#ifdef BILL
                CALLGRIND_TOGGLE_COLLECT;
#endif
                auto stop=Clock::now();
                if(sum&&v!=sum)throw Incomplete{};
                sum=v;
                cout<<"paid,"<<a.name<<","<<r<<","<<std::chrono::duration<double,std::milli>(stop-start).count()<<","<<v<<"\n";
            };
            (run(arm),...);
        }
    }
}
int main(int argc,char **argv) {
    if(argc<3)return 1;
    Input x(argv[1]);
    price(x,atoi(argv[2]),argc==4?atoi(argv[3]):-1,Arm<10,3,WHOLE>{},Arm<10,3,DEPOSIT>{},Arm<10,3,SHIFT>{},Arm<10,3,WIDE>{},Arm<10,4,WHOLE>{},Arm<10,4,SHIFT>{},Arm<9,4,SHIFT>{},Arm<11,4,SHIFT>{});
}
