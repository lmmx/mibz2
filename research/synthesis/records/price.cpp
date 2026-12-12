#include "light.hpp"
#include <ctime>
#include <random>
using namespace records;
static W now(){timespec x{};if(clock_gettime(CLOCK_THREAD_CPUTIME_ID,&x))std::abort();return W(x.tv_sec)*1000000000+x.tv_nsec;}
int main(int argc,char**argv){
    if(argc<2)return 2;
    Shift a;Narrow b;Layer c;
    int n=argc>2?std::atoi(argv[2]):431,reps=argc>3?std::atoi(argv[3]):10;
    std::mt19937 rng(430);
    std::cout<<"block,trial,arm,ns\n";
    for(int i=0;i<n;i++){
        auto t=Tape::load(stem(argv[1],i));Raw r(t);int m=t.alphabet.size();
        a.answer.resize(r.rank.size());b.answer.resize(r.rank.size());c.answer.resize(r.rank.size());
        a.run(r,m);auto ref=a.answer;
        VI seq{0,1,2,3,4};
        for(int j=0;j<=reps;j++){
            std::shuffle(seq.begin(),seq.end(),rng);
            for(int arm:seq){
                W t0=now();
                switch(arm){
                    case 0:a.run(r,m);break;
                    case 1:b.run(r,m);break;
                    case 2:c.run<false>(r,m);break;
                    case 3:c.go<false>(r,m);break;
                    case 4:c.go<true>(r,m);break;
                }
                W ns=now()-t0;
                auto&d=arm==0?a.answer:arm==1?b.answer:c.answer;
                assert(d==ref);
                std::cout<<i<<','<<j<<','<<arm<<','<<ns<<'\n';
            }
        }
    }
}
