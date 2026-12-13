#include "lchange.hpp"
#include <unordered_map>
wide swap_at(wide z,u a){
    wide t=((z>>a)^(z>>(a+2)))&3;
    return z^(t<<a)^(t<<(a+2));
}
void test(u s,u n,u words){
    V<Necklace> a;Necklace p;
    for(u j=0;j<words;j++)if(p.build(n,s,j))a.push_back(p);
    V<V<u>> keys(a.size(),V<u>(n));
    for(u d=0;d<n;d++){
        std::map<V<u>,V<Member>> q;
        for(u j=0;j<a.size();j++){
            auto&t=a[j];
            for(u r=0;r<n;r++)keys[j][r]=keys[j][r]*s+t.word[(t.sa[r]+d)%n];
            q[keys[j]].push_back(t.row);
        }
        u ambiguous=0,classes=0,isolated=0,fail=0,cut=0,extra=0,overlap=0;
        Member ex{},other{};
        for(auto&[k,g]:q)if(g.size()>1){
            u m=g.size();ambiguous+=m;classes++;
            std::unordered_map<wide,u> ind;
            for(u i=0;i<m;i++)assert(ind.emplace(g[i].L,i).second);
            V<u> at;
            for(u j=1;j<n;j++)if(k[j-1]/s==k[j]/s)at.push_back(2*(n-1-j));
            Forest both(m),far(m);
            for(u i=0;i<m;i++){
                bool reach=false,cross=false;
                for(u a:at){
                    wide x=swap_at(g[i].L,a);if(x==g[i].L)continue;
                    assert(!ind.contains(x));
                    for(u b:at)if(b!=a){
                        wide y=swap_at(x,b);auto it=ind.find(y);if(it==ind.end())continue;
                        u j=it->second;assert(j!=i);
                        both.join(i,j);reach=true;
                        if(a+2!=b&&b+2!=a){far.join(i,j);cross=true;}
                    }
                }
                isolated+=!reach;overlap+=!cross;
            }
            extra+=far.n-1;
            if(both.n==1)continue;
            if(!fail){
                ex=g[0];
                for(u j=1;j<m;j++)if(both.get(0)!=both.get(j)){other=g[j];break;}
            }
            fail++;cut+=both.n-1;
        }
        if(!classes)break;
        std::cout<<s<<'\t'<<n<<'\t'<<d+1<<'\t'<<a.size()<<'\t'<<ambiguous<<'\t'<<classes;
        for(u h:{isolated,fail,cut,overlap,extra})std::cout<<'\t'<<h;
        for(auto v:{ex,other}){
            if(fail)std::cout<<'\t'<<digits(v.word,n)<<'\t'<<digits(v.L,n);
            else std::cout<<"\t-\t-";
        }
        std::cout<<std::endl;
    }
}
int main(){
    std::cout<<"alphabet\tn\tk\tnecklaces\tambiguous\tclasses\tisolated\tfail\textra\toverlap_only\textra_far\tword1\tL1\tword2\tL2\n";
    for(u s:{2,3,4}){
        u words=1;
        for(u n=1;n<=(s==2?19:s==3?11:9);n++)test(s,n,words*=s);
    }
}
