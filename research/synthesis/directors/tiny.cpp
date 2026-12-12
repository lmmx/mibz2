#include "narrow.hpp"
#include "bitmap.hpp"
#include <random>
#include <iostream>
using namespace direct;
U tested=0,packets=0,maxw=0,maxn=0;
void trial(const vector<D>& ranks,const vector<D>& widths,unsigned stride,std::mt19937& rng){
    Bytes data;
    vector<D> words;
    for(unsigned i=0;i<ranks.size();i++){
        D r=ranks[i],k=widths[i];
        words.push_back((k<<8)|r);maxw=std::max<U>(k,maxw);
        if(r)data.push_back(r+1);else {assert(!i);++k;}
        while(k>1){data.push_back(k&1);k>>=1;}
    }
    unsigned n=data.size();maxn=std::max<U>(n,maxn);
    data.resize(n+96,200);  // nonzero end, then guarded lookahead
    vector<D> holder(words.size()+5,0xdeadbeefu);
    D* stop=convert(data.data(),n+1,holder.data());
    assert(std::equal(words.begin(),words.end(),holder.data(),stop));
    Out v{holder.data()};
    for(unsigned i=0;i<n;){
        Group g;
        unsigned k=std::min(n-i,stride?stride:1+unsigned(rng()%3));
        for(unsigned j=0;j<k;j++)g.add(data[i+j],1);
        v.put<true>(g.pack());
        i+=k;++packets;
    }
    auto x=v.finish(holder.data());
    assert(std::equal(words.begin(),words.end(),x.first,x.second));
    ++tested;
}
int main(){
    std::mt19937 rng(20261212);
    for(int i=0;i<12000;i++){
        int n=rng()%160;
        vector<D> r(n),w(n);
        for(int j=0;j<n;j++){
            r[j]=1+rng()%127;w[j]=rng()%10?1+rng()%4:1+rng()%900000;
        }
        if(n&&i%2)r[0]=0;
        for(int k=0;k<=3;k++)trial(r,w,k,rng);
    }
    for(D v=0;v<20;v++)for(D x:{0,1,125,253})for(D b:{0,1}){
        D w=(1u<<v)+b*((1u<<v)-1);
        for(int k=0;k<=3;k++)trial({x},{w},k,rng);
    }
    for(unsigned n=0,m=1;n<=8;n++,m*=4){
        for(unsigned id=0;id<m;id++){
            vector<D> r,w;int j=-1;
            D x=id;
            for(unsigned i=0;i<n;i++){
                D a=x&3;x>>=2;
                if(a>1){++j;r.push_back(a-1);w.push_back(1);}
                else{
                    if(j<0){++j;r.push_back(0);w.push_back(1);}
                    w[j]=digit(w[j],1+a);
                }
            }
            if(!r.empty()&&r[0]==0)--w[0];
            for(int k=0;k<=3;k++)trial(r,w,k,rng);
        }
    }
    std::cout<<"checks "<<tested<<" packets "<<packets<<" max width "<<maxw<<" longest "<<maxn<<"\n";
}
