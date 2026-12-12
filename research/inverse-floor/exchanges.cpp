#include "exchanges.hpp"
using namespace std;using namespace payload;
int main(int argc,char**argv){
    assert(argc==2);Survey v;
    cout<<"block\tn\tbytes\tbegin\tbits\tsymbols\truns\tcandidates\tlegal\ttimeout\tcut\tall\tbalanced\tiso\tfree\tleft\tright\teither\tboth\tmoves\tmaxmove\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){
        v.find(z,l);
        for(u p:{0,25,50,75,90,95,98,99}){
            u pop=0,balanced=0,iso=0,free=0,left=0,right=0,either=0,both=0,moves=0,mx=0;
            u next=0,n=0,m=0,f=0,r=0;
            for(auto&a:v.flips){
                if(wide(a.bit(z))*100<wide(p)*(z.end-z.beg))continue;
                ++pop;
                bool begin=a.right()<l.decoded.size()/2,end=a.left()>=l.decoded.size()/2;
                if((begin||end)&&a.first>=n){n=a.stop;either++;}
                if(a.delta)continue;
                ++balanced;iso+=a.fixed;
                if(a.first>=next){free++;next=a.stop;moves+=a.cost;mx=max(mx,a.cost);}
                if(begin&&a.first>=f){f=a.stop;left++;}
                if(end&&a.first>=r){r=a.stop;right++;}
                if((begin||end)&&a.first>=m){m=a.stop;both++;}
            }
            cout<<i<<'\t'<<z.n<<'\t'<<l.decoded.size()<<'\t'<<z.beg<<'\t'<<z.end-z.beg<<'\t'
                <<z.symbol.size()<<'\t'<<z.runs.size()<<'\t'<<v.possible<<'\t'<<v.admit<<'\t'<<v.timeout<<'\t'
                <<p<<'\t'<<pop<<'\t'<<balanced<<'\t'<<iso<<'\t'<<free<<'\t'<<left<<'\t'<<right<<'\t'
                <<either<<'\t'<<both<<'\t'<<moves<<'\t'<<mx<<'\n';
        }
    });
}
