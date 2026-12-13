#include "policy.hpp"
using namespace launch;
namespace {
struct Target{int cap,bias;};
struct Meter{
    int peak=0,non=0,bad=0,so=0,changed=0,total=0,only=0;
    void test(const Jobs&a,int b,int cutoff,int shift){
        vector<Clock::Mask>w((a.size+63+b)/64);
        V time(a.q.size());int high=0;
        for(int j=0;j<int(a.q.size());j++){
            auto c=a.q[j];
            Ends e(c,b);int t=1;
            for(int k=c.l;k<c.r;k++)t=max(t,time[k]+1);
            if(c.w<=cutoff)t=max(t,shift);
            auto mask=(e.l>e.y?w[e.l]:0)|(e.r>e.y?w[e.r]:0);
            int d=Clock::next(t,mask);assert(d<32);
            w[e.x]|=Clock::flag(d);w[e.y]|=Clock::flag(d);
            time[j]=d;
            high=max(high,d);bad+=d>11;changed+=c.t!=d;total+=d;only+=d==11;
        }
        peak=max(peak,high);non+=high>11;so+=high;
    }
};
}
int main(int argc,char**argv){
    if(argc<2)return 2;
    std::ifstream f(argv[1]);
    vector<Target>r={{0,1}};
    for(int t:{2,3,4,5,6,7,8,12,16,24,32,48,64})for(int d=2;d<=8;d++)r.push_back({t,d});
    vector<Meter> m[2]={vector<Meter>(r.size()),vector<Meter>(r.size())};
    for(int j=0;j<431;j++){
        Jobs a(f);for(int i=0;i<int(r.size());i++)for(int k=0;k<2;k++)m[k][i].test(a,k*32,r[i].cap,r[i].bias);
    }
    std::cout<<"offset,width,min,top,over,blocks,full,sum,changed,dates\n";
    for(int i=0;i<int(r.size());i++)for(int k=0;k<2;k++){
        auto x=m[k][i];std::cout<<32*k<<','<<r[i].cap<<','<<r[i].bias<<','<<x.peak<<','<<x.bad<<','<<x.non<<','<<x.only<<','<<x.so<<','<<x.changed<<','<<x.total<<'\n';
    }
}
