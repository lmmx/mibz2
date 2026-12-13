#include "lchange.hpp"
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
        u ambiguous=0,classes=0,big=0,maximum=0,fail[4]={},cut[4]={};
        Member ex{},other{};
        for(auto&[k,g]:q)if(g.size()>1){
            u m=g.size();V<u> best(m,n+1),pair(m,inf);
            ambiguous+=m;classes++;big=std::max(big,m);
            Forest f[4]={Forest(m),Forest(m),Forest(m),Forest(m)};
            for(u i=0;i<m;i++)for(u j=0;j<i;j++){
                wide w=g[i].L^g[j].L;
                u c=std::popcount((w|(w>>1))&0x5555555555555555ull);
                assert(c>=2&&c<=n);
                if(c<best[i]){best[i]=c;pair[i]=j;}
                if(c<best[j]){best[j]=c;pair[j]=i;}
                if(c<=6){
                    u b=c<=4?c-2:3;
                    for(;b<4;b++)f[b].join(i,j);
                }
            }
            for(u j=0;j<4;j++)if(f[j].n>1){fail[j]++;cut[j]+=f[j].n-1;}
            for(u i=0;i<m;i++)if(best[i]>maximum){maximum=best[i];ex=g[i];other=g[pair[i]];}
        }
        if(!classes)break;
        std::cout<<s<<'\t'<<n<<'\t'<<d+1<<'\t'<<a.size()<<'\t'<<ambiguous<<'\t'<<classes<<'\t'<<big<<'\t'<<maximum;
        for(u j=0;j<4;j++)std::cout<<'\t'<<fail[j]<<'\t'<<cut[j];
        for(auto v:{ex,other})std::cout<<'\t'<<digits(v.word,n)<<'\t'<<digits(v.L,n);
        std::cout<<std::endl;
    }
}
int main(){
    std::cout<<"alphabet\tn\tk\tnecklaces\tambiguous\tclasses\tlargest\tmax_min";
    for(u k:{2,3,4,6})std::cout<<"\tfail"<<k<<"\textra"<<k;
    std::cout<<"\tword1\tL1\tword2\tL2\n";
    for(u s:{2,3}){
        u words=1;
        for(u n=1;n<=(s==2?17:10);n++)test(s,n,words*=s);
    }
}
