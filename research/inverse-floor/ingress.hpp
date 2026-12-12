#pragma once
#include "payload.hpp"
namespace ingress{
using namespace payload;
using Words=V<u>;
struct Cell{
    u lo=0,end=0,bit=0,row=0,power=0;
    // Touches in order of first appearance, then final recency order.
    Bytes extract,exit,names;
    Words width,seed;
    u lead=0,tail=0;
    bool choose=false,move=false;
    void enter(u g,u e,u t,bool h){
        lo=g;end=e;bit=t;choose=h;
        extract.clear();exit.clear();width.clear();names.clear();seed.clear();
        lead=tail=0;move=false;
    }
    // Called once for every non-EOB arrival. Rank zero reads the
    // current top and is itself a touch even without a physical move.
    void action(u v){
        u r=v<2?0:v-1,d=extract.size(),at;
        if(r>=d){
            extract.push_back(b(r-d));
            width.push_back(0);
            at=d;
            exit.push_back(b(at));
            r=d;
        }else at=exit[r];
        if(r){std::memmove(exit.data()+1,exit.data(),r);exit[0]=b(at);}
        if(v<2){
            u n=(1+v)<<tail++;
            if(!move)lead+=n;
            else width[at]+=n;
        }else{move=true;tail=0;width[at]++;}
        assert(tail<21);
    }
};
struct Boundary{
    Front list;
    std::array<u,256> hist{};
    u x=0,pow=0;
    explicit Boundary(const Front&input):list(input){}
    void apply(Cell&c){
        c.row=x;c.power=pow;
        u d=c.extract.size();
        assert(d<=list.n&&pow<=20);
        c.names.resize(d);c.seed.resize(d);
        for(u j=0;j<d;j++){
            u at=c.extract[j];
            assert(j+at<list.n);
            b a=c.names[j]=list.s[at];
            std::memmove(list.s.data()+at,list.s.data()+at+1,list.n-j-at-1);
            c.seed[j]=hist[a];
            u w=c.width[j]+(j==0?(c.lead<<pow):0);
            hist[a]+=w;x+=w;
            assert(x<=900000);
        }
        std::memmove(list.s.data()+d,list.s.data(),list.n-d);
        for(u j=0;j<d;j++)list.s[j]=c.names[c.exit[j]];
        pow=c.tail+(c.move?0:pow);
    }
    void finish(V<Cell>&cells,u size)const{
        std::array<u,256> base;
        std::exclusive_scan(hist.begin(),hist.end(),base.begin(),0u);
        for(u i=0;i<size;i++){
            auto&c=cells[i];
            for(u j=0;j<c.seed.size();j++)c.seed[j]+=base[c.names[j]];
        }
    }
};
// The only access to prior symbol truth for choosing a partition
// is the explicit widest-first oracle. Others use header widths only.
struct Partition{
    enum Method {N,Whole,Oracle,K1,K8,K32,K128,Blockwise,Num};
    static constexpr const char*names[]={"N","whole","width","K1","K8","K32","K128","block"};
    static constexpr u stride[]={0,0,0,1,8,32,128,65536};
    Words order,h,score;
    Bytes early;
    void make(const Block&z,Method how){
        u m=z.which.size();early.assign(m,0);
        if(how>=K1){std::fill(early.begin(),early.end(),1);return;}
        h.resize(m);score.assign(m,0);order.resize(m);
        for(u g=0;g<m;g++){
            const auto&t=z.tables[z.which[g]];
            h[g]=(1u<<(20-t.len[0]))+(1u<<(20-t.len[1]));
        }
        if(how==Oracle){
            u power=0;
            for(u j=0;j+1<z.symbol.size();j++){
                u v=z.symbol[j];
                score[j/50]+=v<2?(v+1)<<power:1;
                power=v<2?power+1:0;
            }
        }else if(how==Whole)score=h;
        else for(u i=0;i<m;i++)
            score[i]=3*h[i]+h[i?i-1:i]+h[std::min(i+1,m-1)];
        std::iota(order.begin(),order.end(),0u);
        std::stable_sort(order.begin(),order.end(),[&](u i,u j){return score[i]>score[j];});
        u take=m/2;
        if(how==Whole)while(take&&order[take]==order[take-1]+1&&
            z.which[order[take]]==z.which[order[take-1]])take--;
        for(u i=0;i<take;i++)early[order[i]]=1;
    }
    u stop(u at,Method how)const{
        if(stride[how])return std::min<u>(early.size(),at+stride[how]);
        u i=at+1;
        while(i<early.size()&&early[i]==early[at])i++;
        return i;
    }
};
struct Price{
    wide parts=0,origins=0,lead=0,carry=0,exp=0,digits=0,moves=0,
         active=0,external=0,raw=0,bits=0,footprint=0,pad=0,extract=0,
         onlydigits=0,empty=0,upper=0,local=0,seedbits=0,nomtf=0,tail=0;
    u maxd=0;
    void add(const Cell&c,const Block&z,u endbit){
        u d=c.extract.size();
        parts++;origins+=d;lead+=c.lead>0;carry+=c.lead&&c.power;
        exp+=c.power!=0;onlydigits+=c.lead&&!c.move;empty+=!d;maxd=std::max(maxd,d);
        bits+=endbit-c.bit;
        for(u j=c.lo*50;j<c.end*50&&j+1<z.symbol.size();j++){
            u v=z.symbol[j];
            if(v<2)digits++;else moves++;
        }
        raw+=std::accumulate(c.width.begin(),c.width.end(),0u)+(c.lead<<c.power);
        upper+=z.used.n;
        active+=d;
        for(u j=0;j<d;j++){
            extract+=c.extract[j];
            external+=z.used.n-j-c.extract[j]-1; // bytes moved when removing
        }
        tail+=z.used.n-d;
    }
    void wire(u hist,u n,u d,u charged){
        footprint+=charged;pad+=hist;local+=n*13+(d*20+7)/8;
        seedbits+=d*20;
        nomtf+=n*17+(d*20+7)/8;
    }
    void print(const char*n,const char*p)const{
        std::cout<<n<<'\t'<<p;
        for(wide v:{parts,origins,lead,carry,exp,digits,moves,raw,bits,footprint,pad,
                    extract,onlydigits,empty,upper,external,tail,seedbits,local,nomtf})
          std::cout<<'\t'<<v;
        std::cout<<'\t'<<maxd<<'\n';
    }
};
}
