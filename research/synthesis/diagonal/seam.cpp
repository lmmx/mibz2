// Independent dense witness for which seams fall inside a five-byte token.
// This is an offline diagnostic only. The grammar probe never sees lf or back.
#include "test.hpp"
using namespace diag;
int main(int argc,char **argv) {
    if (argc!=2) return 1;
    std::cout<<"block,n,hits,internal,offset3,offset2,offset1,offset0,atstart,positiveoffset,all_fuel,maxoffset,unique,internalsteps";
    for (int g=0;g<16;++g) std::cout<<",pattern"<<g;
    std::cout<<'\n';
    for (int i=0;i<431;i++){
        auto z=read(stem(argv[1],i));
        if (z.n<65536) continue;
        auto plan=project(z,counts(z));
        assert(!plan.stats.competing);
        vector<int> lf(z.n,-1),back(z.n);
        for(auto t:z.runs) for(int j=0;j<t.len;++j) {
            back[t.source+j]=t.dest+j;
            if (t.len>16 && t.source+j!=z.primary) lf[t.source+j]=t.dest+j;
        }
        int gain[16]={},a[5]={},atstart=0,interior=0,fuel=0,m=0,h=0,extra=0;
        vector<bool> seen(z.n);
        for(auto p:plan.edits) {
            int q=p.row,pat=0;
            for(int j=0;j<4;j++) {
                if(lf[q]<0) pat|=1<<j;
                q=back[q];
            }
            gain[pat]++;
            int x=p.row,k=0;
            while(lf[x]>=0) {
                if(!seen[x]) ++h;
                seen[x]=true;x=lf[x];++k;
                assert(k<=z.n);
            }
            ++a[std::max(4-k,0)];
            atstart+=(k==4);interior+=(k>=1);fuel+=k+1;m=std::max(k,m);
            if(k>=4)extra+=k;
        }
        std::cout<<i<<','<<z.n<<','<<plan.edits.size();
        for(int j:a) std::cout<<','<<j;
        std::cout<<','<<atstart<<','<<interior<<','<<fuel<<','<<m<<','<<h<<','<<extra;
        for(int w:gain) std::cout<<','<<w;
        std::cout<<'\n';
    }
}
