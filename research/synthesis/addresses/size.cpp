#include "demands.hpp"
#include <sstream>
using namespace demands;
namespace{
int tests=0;
std::string run(const Column&c,int id,const std::string&choices){
    if(id<0&&Dense(c).period!=c.n)return {};
    Search s(c,'R',0);Census price(s);
    Gaps q(s);std::ostringstream o;
    for(char key:choices){
        price.set(s,key);Table a(s,q);
        int active=0,peak=0,fill=0,res=0,usage=0,one=0,literals=0,good=0,need=0,sole=0,wide1=0;
        int lastHits=0,lastBytes=0,copies=0,bytes=0,full=0,fullCopy=0,fullBytes=0,oneKey=0,singletons=0;
        VI records(q.r,-1),opened(a.fresh),live(q.r),use(q.r);
        a.visit(s,q,[&](int i,int x,int,int length,bool hit,bool close,const auto&,
                         const auto&,const auto&){
            int strip=q.owner[x],span=s.base[strip].end-s.base[strip].begin;
            if(close){
                auto&p=a.part[i];
                if(a.width(i)>1){
                    wide1+=length==1;
                    if(p.used>1){
                        fill+=a.width(i);res+=a.width(i)-p.firstWidth;
                        usage++;one+=length==1;sole+=p.used==2;
                        if(length>1){
                            good++;need+=a.width(i)-p.firstWidth;
                            active++;peak=max(peak,active);use[strip]++;
                            live[strip]++;opened[i]=live[strip];
                            if(span==a.width(i))full++;
                        }
                    }
                    if(length>1)records[strip]=i;
                }
            }else if(hit){
                if(length==1)literals++;
                else{
                    copies++;bytes+=length;
                    if(span==a.width(i)){fullCopy++;fullBytes+=length;}
                    if(records[strip]==i){lastHits++;lastBytes+=length;}
                    if(--a.part[i].used==1){
                        assert(a.part[i].used==1);
                        live[strip]--;active--;
                    }
                }
            }
        });
        assert(!active&&a.fresh+copies+literals==a.call&&a.fresh+bytes+literals==q.n);
        if(id<0){tests++;continue;}
        int maxUse=0,maxlive=0;
        for(int j=0;j<q.r;j++){
            oneKey+=use[j]==1;singletons+=s.base[j].end-s.base[j].begin==1;
            maxUse=max(maxUse,use[j]);
        }
        for(int k:opened)maxlive=max(maxlive,k);
        o<<id<<','<<key<<','<<s.n<<','<<q.r<<','<<singletons<<','<<a.fresh<<','<<a.call<<','<<a.wide<<','<<wide1<<','<<usage<<','<<one<<','<<sole<<','
            <<good<<','<<fill<<','<<res<<','<<need<<','<<peak<<','<<maxUse<<','<<maxlive<<','<<oneKey<<','<<literals<<','<<copies<<','<<bytes<<','
            <<lastHits<<','<<lastBytes<<','<<full<<','<<fullCopy<<','<<fullBytes<<'\n';
    }
    return o.str();
}
}
int main(int argc,char**argv){
    if(argc<2)return 2;
    int n=argc>2?std::atoi(argv[2]):431;
    std::string choices=argc>3?argv[3]:"JIRM";
    diag::synthetic([&](const Column&c){run(c,-1,choices);});
    std::cerr<<"synthetic "<<tests<<'\n';
    vector<std::string> out(n);
    #pragma omp parallel for schedule(dynamic)
    for(int i=0;i<n;i++){
        out[i]=run(read(stem(argv[1],i)),i,choices);
        if(i%50==0)std::cerr<<i<<'\n';
    }
    std::cout<<"i,k,n,r,singleton,fresh,calls,wide,wide1,used,one,twice,good,fill,res,need,peak,maxUse,maxLive,oneKey,literals,copies,bytes,lastHits,lastBytes,full,fullCopy,fullBytes\n";
    for(auto&s:out)std::cout<<s;
}
