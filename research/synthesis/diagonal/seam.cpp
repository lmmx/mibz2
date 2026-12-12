#include "test.hpp"
using namespace diag;
int main(int argc,char **argv){
 std::cout<<"block,n,hits,internal,offset3,offset2,offset1,offset0,atstart,positiveoffset,all_fuel,maxoffset,unique,internalsteps\n";
 for(int i=0;i<431 && argc==2;i++){
 auto z=read(stem(argv[1],i));if(z.n<65536)continue;
 auto plan=project(z,counts(z));
 assert(!plan.stats.competing);
 std::vector<int> lf(z.n,-1);
 for(auto t:z.runs)if(t.len>16)for(int j=0;j<t.len;++j)if(t.source+j!=z.primary)lf[t.source+j]=t.dest+j;
 int a[5]={},b=0,c=0,fuel=0,m=0,h=0,extra=0;
 std::vector<bool> seen(z.n);
 for(auto p:plan.edits){
 int x=p.row,k=0;
 while(lf[x]>=0){if(!seen[x])++h;seen[x]=true;x=lf[x];++k;if(k>z.n)abort();}
 ++a[std::max(4-k,0)];
 b+=(k==4);c+=(k>=1);fuel+=k+1;m=std::max(k,m);
 if(k>=4)extra+=k;
 }
 std::cout<<i<<','<<z.n<<','<<plan.edits.size();for(int j:a)std::cout<<','<<j;std::cout<<','<<b<<','<<c<<','<<fuel<<','<<m<<','<<h<<','<<extra<<'\n';
 }
}
