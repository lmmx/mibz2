#include "toll.hpp"
using namespace toll;
struct Total{
    wide picked=0,bits=0,entries=0,continuations=0,chain=0,lines=0,
        edges=0,large=0,pieces=0,single=0,components=0,prefix=0,suffix=0;
    u prevline=inf;
    void print(const char*name,u fraction)const{
        std::cout<<name<<'\t'<<fraction;
        for(wide v:{picked,bits,entries,continuations,chain,lines,edges,large,pieces,
                    single,components,prefix,suffix})std::cout<<'\t'<<v;
        std::cout<<'\n';
    }
};
struct Schedule{
    static constexpr const char*names[]={"forward","reverse","random","H","Hr","N","bits","width","whole"};
    static constexpr u fractions[]={10,25,50,75,90,100};
    Total total[std::size(names)][std::size(fractions)]{};
    V<u> head,link,len,key,group;
    void score(u id,const Block&z,const V<u>&order){
        u m=z.which.size();
        auto count=[&](u g){return std::min<u>(50*g,z.symbol.size());};
        len.assign(z.n,1);Bytes active(m,0);u k=0,links=0;
        int mass=0,pieces=0;
        auto change=[&](u n,int delta){if(n>=B){mass+=int(n)*delta;pieces+=delta;}};
        for(u j=0;j<std::size(fractions);j++){
            u upto=m*fractions[j]/100;
            if(id==8)while(upto&&upto<m&&group[order[upto]]==group[order[upto-1]])upto--;
            assert(upto>=k);
            while(k<upto){
                u g=order[k++];active[g]=1;
                for(u i=head[g];i;i=link[i]){
                    ++links;
                    u a=len[i-1],b=len[i],c=a+b;
                    assert(i>=a&&i+b<=z.n);
                    change(a,-1);change(b,-1);change(c,1);
                    len[i-a]=len[i+b-1]=c;
                }
            }
            Total&t=total[id][j];
            t.picked+=k;t.large+=mass;t.pieces+=pieces;
            t.edges+=links;t.components+=z.n-links;
            t.prefix+=len[0];t.suffix+=len.back();
            for(u i=0;i<m;i++)if(active[i]){
                u a=count(i),b=count(i+1);
                if(a==b)continue;
                if(!i||!active[i-1]){
                    t.entries++;
                    if(i&&z.symbol[a-1]<2&&z.symbol[a]<2)t.chain++;
                    if(i&&z.symbol[a]<2)t.continuations++;
                }
                t.bits+=z.bits[b]-z.bits[a];
                u from=z.bits[a]/512,to=(z.bits[b]-1)/512;
                t.lines+=to-from+1-u(from==t.prevline);t.prevline=to;
            }
            u paid=0,spans=0,parts=0,begin=0;
            for(u i=1;i<=z.n;i++)if(i==z.n||!active[key[i]]){
                u n=i-begin;parts++;if(n==1)t.single++;
                if(n>=B){spans++;paid+=n;}
                if(!begin)assert(len[0]==n);
                if(i==z.n)assert(len.back()==n);
                begin=i;
            }
            assert(parts==z.n-links&&paid==u(mass)&&spans==u(pieces));
        }
        assert(mass==int(z.n>=B?z.n:0)&&links+1==z.n);
    }
    void add(u block,const Block&z,const Lap&l){
        u m=z.which.size();
        assert(m>=(z.symbol.size()+49)/50);
        V<u> h(m),n(m),rnd(m),bits(m),width(m),order(m);
        group.resize(m);head.assign(m,0);link.resize(z.n);key.resize(z.n);
        Layout::codes(z,[&](u x,u w,u j){
            width[j/50]+=w;
            for(u v=x;v<x+w;v++)key[l.when[v]]=j/50;
        });
        for(u i=1;i<z.n;i++){u g=key[i];link[i]=head[g];head[g]=i;}
        u rng=0x243f6a88u+block;
        for(u i=0;i<m;i++){
            const auto&tab=z.tables[z.which[i]].len;
            h[i]=(1u<<(20-tab[0]))+(1u<<(20-tab[1]));
            bits[i]=z.bits[std::min<u>(z.symbol.size(),50*i+50)]-z.bits[std::min<u>(z.symbol.size(),50*i)];
            group[i]=i&&z.which[i-1]==z.which[i]?group[i-1]:i;
            rng^=rng<<13;rng^=rng>>17;rng^=rng<<5;rnd[i]=rng;
        }
        for(u i=0;i<m;i++)n[i]=3*h[i]+h[i?i-1:i]+h[std::min(i+1,m-1)];
        for(u id=0;id<std::size(names);id++){
            std::iota(order.begin(),order.end(),0);
            if(id==1||id==4)std::reverse(order.begin(),order.end());
            if(id>=2){
                const auto&v=id==2?rnd:id==5?n:id==6?bits:id==7?width:h;
                std::stable_sort(order.begin(),order.end(),
                    [&](u i,u j){return id==6?v[i]<v[j]:v[i]>v[j];});
            }
            score(id,z,order);
        }
    }
    void emit()const{
        std::cout<<"rule\tpercent\tselectors\tbits\tregions\tleading_digit\tinside_chain\tlines\tlinks\tmass\tspans\tsingle\tparts\tprefix\tsuffix\n";
        for(u i=0;i<std::size(names);i++)for(u j=0;j<std::size(fractions);j++)
            total[i][j].print(names[i],fractions[j]);
    }
};
int main(int argc,char**argv){
    assert(argc==2);Schedule schedule;
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){schedule.add(i,z,l);});
    schedule.emit();
}
