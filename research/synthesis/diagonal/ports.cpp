#include "test.hpp"
using namespace diag;
int main(int argc,char** argv) {
    assert(argc==2);
    std::cout<<"block,limit,n,r,short,wires,ports,spans,intersections,over8,over16,mass8,mass16,longest,peakLong,primaryShort\n";
    for (int i=0;i<431;++i) {
        Column c=read(stem(argv[1],i));
        if (c.n<65536) continue;
        vector<int> perm(c.n),width(c.n);
        for (auto t:c.runs) for (int j=0;j<t.len;++j) {
            perm[t.dest+j]=t.source+j;
            width[t.dest+j]=t.len;
        }
        vector<int> seq;
        int x=c.primary;
        do { seq.push_back(width[x]); x=perm[x]; } while (x!=c.primary);
        assert(int(seq.size())==c.n);
        for (int k:{1,2,4,8,16,32,64}) {
            int m=0,w=0,l=0,p=0,spans=0,intersections=0,last=-2;
            auto h=std::find_if(seq.begin(),seq.end(),[&](int u){return u>k;});
            assert(h!=seq.end());
            std::rotate(seq.begin(),h,seq.end());
            int over8=0,over16=0,mass8=0,mass16=0,peak=0,high=0;
            for (int u:seq) {
                if (u<=k) {++m;++l;peak=std::max(peak,l);w=0;}
                else {++w;high=std::max(high,w);l=0;}
                over8+=l==9;over16+=l==17;
                mass8+=l==9?9:l>9;mass16+=l==17?17:l>17;p+=l==1;
            }
            int nw=0,balance=0;
            for (auto t:c.runs) if (t.len>k) {
                ++nw;
                bool prev=false;
                for (int j=0;j<t.len;++j) {
                    int y=t.source+j;
                    if (width[y]<=k) {
                        spans+=last+1!=y; last=y;
                        intersections+=!prev; ++balance;
                    }
                    prev=width[y]<=k;
                }
            }
            assert(balance==p);
            std::cout<<i<<','<<k<<','<<c.n<<','<<c.runs.size()<<','<<m<<','<<nw<<','<<p<<','<<spans<<','<<intersections<<','<<over8<<','<<over16<<','<<mass8<<','<<mass16<<','<<peak<<','<<high<<','<<(width[c.primary]<=k)<<'\n';
        }
    }
}
