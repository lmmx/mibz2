#include "plan.hpp"
using namespace meetings;
int main(int argc,char**argv){
    if(argc!=2)return 1;
    Work job;
    input(argv[1],[&](u i,const V<Stripe>&p,u start,const Bytes&,u,u length){
        Make r(length);discover(p,start,length,r);audit(r.g);assert(i==job.size());
        job.push_back(std::move(r.g));
    });
    std::cout<<"policy,limit,capacity,barriers,ticks,date,release,initial,t0,peak,open\n";
    for(u k:{1,2,3,4,6,8,12,16,24,32,64,128,256,431}){
        for(char m:std::string("QFGL")){
            Plan a(job);
            if(m=='L')a.lanes(k);
            else a.grouped(k,m);
            a.check(true);a.print(m,k,0);
        }
        for(char m:std::string("ER")){
            Plan a(job);a.rolling(k,inf,m=='R');a.check(false);a.print(m,k,0);
        }
    }
    for(u k:{1,2,3,4,5,6,7,8,10,12,16,24,32,48}){
        Plan a(job);a.rolling(431,k*900000,true);a.check(false);a.print('B',k,k*900000);
    }
}
