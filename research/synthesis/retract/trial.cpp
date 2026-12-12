#include <climits>
#include "cone.hpp"
using namespace back;
using std::cout;
constexpr int depths[]={64,256,1024,4096,16384};
int main(int ac,char**av){
 assert(ac==2||ac==3);
 cout<<"block,n,declared,pad,eq,d,kind,depth,width,matching,shortest,frozen,span,peak,access,edges,last_unique,last_majority\n";
 for(int c=0;c<431;c++){
    Block b(av[1],c);
    int n=b.code.size(),t=b.which.size(),pad=t-(n+49)/50;
    if(n<20000)continue;
    if(ac==3&&c>atoi(av[2]))break;
    vector<In> a;
    for(auto& tr:b.trees)a.emplace_back(tr);
    int eq=t-1;
    while(eq>0&&b.which[eq-1]==b.which.back())--eq;
    for(int k=0;k<4;k++){
        int h=k==0?n-1:k==1?(t-pad)*50-1:t*50-1;
        int l=k==0?n-1:k==1?(t-pad-1)*50:(k==3?std::max(eq,t-8):t-8)*50;
        int stop=std::max(0,l-depths[4]);
        run(b,a,l,h,stop,[&](int i,const vector<State>& u,int m,const Probe& q){
            int j=l-i;
            if(!std::binary_search(std::begin(depths),std::end(depths),j))return false;
            int low=INT_MAX,high=0,min=INT_MAX,max=0;
            for(auto[x,_,r]:u){
                low=std::min(low,x);high=std::max(high,x);
                min=std::min(min,r);max=std::max(max,r);
            }
            cout<<c<<","<<n<<","<<t<<","<<pad<<","<<t-eq<<","<<j<<","<<k<<","<<n-i<<","<<u.size()<<","<<m<<","<<min<<","<<(min==max)<<","<<high-low<<","<<q.peaks<<","<<q.access<<","<<q.edges<<","<<q.single<<","<<q.first<<"\n";
            return true;
        });
    }
    cout.flush();
 }
}
