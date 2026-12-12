#include "bitmap.hpp"
#include "narrow.hpp"
#include <memory>
#include <chrono>
#include <random>
#ifdef BILL
#include <valgrind/callgrind.h>
#endif
using namespace direct;
using std::cout;
struct Inputs {
    vector<Block> x;
    vector<vector<D>> ref;
    vector<D> out=vector<D>(910000);
    explicit Inputs(const string& root){
        for(int i=0;i<431;i++){
            x.emplace_back(root,i);auto& b=x.back();
            auto c=diag::read(stem(root,i));
            vector<D> w;
            auto mtf=b.alpha;
            for(auto r:c.runs){
                auto it=std::find(mtf.begin(),mtf.end(),r.symbol);assert(it!=mtf.end());
                int v=it-mtf.begin();
                w.push_back((r.len<<8)|v);
                std::rotate(mtf.begin(),it,it+1);
            }
            ref.push_back(std::move(w));
        }
    }
};
template<class T> struct Bench{
    string tag;
    std::unique_ptr<T> t=std::make_unique<T>();
    void check(Inputs& e){
        for(unsigned i=0;i<e.x.size();i++){
            auto a=t->template run<true>(e.x[i],e.out.data());
            if(a.pos!=unsigned(e.x[i].pos.back())||!std::equal(a.first,a.last,e.ref[i].begin(),e.ref[i].end()))throw std::logic_error(tag+" "+std::to_string(i));
        }
        if constexpr(!std::is_same_v<T,Bitmap<10>>&&!std::is_same_v<T,Bitmap<9>>){
            auto& f=t->f;
            cout<<"table,"<<tag<<","<<f.groups<<","<<f.steps<<","<<f.tail<<","<<f.slow<<","<<f.builds<<","<<f.bits<<","<<f.slots<<","<<f.extra<<","<<f.empty<<","<<f.one<<","<<f.two<<","<<f.three<<","<<f.bridge<<","<<f.work<<"\n";
        }
    }
    __attribute__((noinline)) U run(Inputs& e){
        U h=1;
        for(auto& x:e.x){
            Result a=t->template run<false>(x,e.out.data());
            asm volatile("" : : "r"(a.first) : "memory");
            h=h*34267531+(a.last-a.first)+a.first[(a.last-a.first)/2]+a.pos;
        }
        return h;
    }
};
template<class...Ts>void run(Inputs& e,int repeats,Ts...items){
    (items.check(e),...);
    std::mt19937 rng(20261212);int cnt=sizeof...(items);
    vector<int> order(cnt);std::iota(order.begin(),order.end(),0);
    for(int k=0;k<repeats;k++){
        std::shuffle(order.begin(),order.end(),rng);U h=0;
        for(int v:order){
            auto t=0;
            auto visit=[&](auto& b){
                if(t++!=v)return;
                auto start=std::chrono::steady_clock::now();
#ifdef BILL
                CALLGRIND_TOGGLE_COLLECT;
#endif
                U d=b.run(e);
#ifdef BILL
                CALLGRIND_TOGGLE_COLLECT;
#endif
                double ms=std::chrono::duration<double,std::milli>(std::chrono::steady_clock::now()-start).count();
                if(h&&h!=d)throw Incomplete{};
                h=d;cout<<"price,"<<b.tag<<","<<k<<","<<ms<<","<<d<<"\n";
            };
            (visit(items),...);
        }
    }
}
int main(int argc,char** argv){
    if(argc!=3)return 1;
    Inputs e(argv[1]);
    run(e,atoi(argv[2]),Bench<Bitmap<10>>{"bits10"},Bench<Pack<10>>{"pack10"},Bench<Bitmap<9>>{"bits9"},Bench<Pack<9>>{"pack9"},Bench<Narrow<10>>{"slim10"},Bench<Narrow<9>>{"slim9"});
}
