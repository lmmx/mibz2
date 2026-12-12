#pragma once
#include "shorten.hpp"
namespace reorder{
using namespace shorten;
struct Tape{
    b bit[512]{};
    u w=0,r=0;
    void put(wide x,u count){
        assert(w+count<=512&&count<=48);
        for(u j=0;j<count;j++){bit[w++]=x&1;x>>=1;}
        assert(!x);
    }
    wide pull(u count){
        assert(r+count<=512&&count<=48);
        wide x=0;
        for(u j=0;j<count;j++)x|=wide(bit[r++])<<j;
        return x;
    }
};
// Observation 0 uses straight comparisons. 1 exposes paths in one
// equal-spelling group. 2 permits paths through the full spelling line.
struct PathKey{
    u depth=0;
    wide shape=0;
    u target=0;
    auto operator<=>(const PathKey&)const=default;
};
struct Hidden:factor::Alphabet{
    u prefix=0,c=0;
    u triangular(u a)const{return a*(2*t+3-a)/2;}
    wide write(const Group&g,Slot&s,bool reversed=false){
        read(g,reversed);assert(!reversed||(t==2&&len[0]==3&&len[1]==3));assert(k<=16&&k>=10&&t>=2);
        Tape tape;
        tape.put(k!=16,1);if(k!=16)tape.put(k,4);
        tape.put(t!=2,1);if(t>2)tape.put(t!=3,1);
        if(t>3)tape.put(t-4,4);
        u rank=0;
        for(u i=1;i<t;i++)rank+=factor::choose(offset[i]-1,i);
        auto len=triangular(num[1])+num[2];
        tape.put(rank*factor::choose(t+2,2)+len,std::bit_width(shape_choices()-1));
        assert(tape.w+(bits())==27+30*(16-k));
        prefix=t==2?0:g.common(c);assert(prefix<=2);
        if(t!=2){
            tape.put(prefix,2);
            tape.put(c>>(8*(3-prefix)),8*prefix);
        }
        for(u j=0;j<t;j++)if(this->len[j]>prefix){
            u n=8*(this->len[j]-prefix);
            tape.put(literal[j]&((1u<<n)-1),n);
        }
        assert(tape.w<=27+30*(16-k)+std::bit_width(variants)-1);
        auto h=u(tape.pull(27));
        s.top((h>>3<<8)|248|(h&7));
        for(u j=k;j<16;j++){
            assert(!(s.a[j]&0x3fffffff));s.a[j]|=u(tape.pull(30));
        }
        return tape.r<tape.w?tape.pull(tape.w-tape.r):0;
    }
    void split(wide value,wide digits[16])const{
        assert(value<variants);
        for(u i=0;i<t;i++){
            auto radix=fact(offset[i+1]-offset[i]);
            digits[i]=value%radix;value/=radix;
        }
        assert(!value);
    }
    // Lexicographic permutation rank. Only ordinary address bits count.
    static wide rank(const Slot&s,u begin,u end){
        wide rank=0;
        for(u i=begin;i<end;i++){
            u r=0;for(u j=i+1;j<end;j++)r+=(s.a[j]&address)<(s.a[i]&address);
            rank=rank*(end-i)+r;
        }
        return rank;
    }
    PathKey path(const Slot&s,u at,u start,u end,u h,u mode)const{
        PathKey r;
        r.target=s.a[at]&address;
        while((r.target>>4)==h){
            auto pos=r.target&15;
            if(mode==1&&(pos<start||pos>=end))break;
            assert(pos<k&&r.depth<15);
            u a=0;while(pos>=offset[a+1])a++;
            r.depth++;r.shape=r.shape*16+offset[a];
            r.target=s.a[pos]&address;
        }
        return r;
    }
    wide pathrank(const Slot&s,u begin,u end,u h,u mode)const{
        if(!mode)return rank(s,begin,end);
        PathKey key[16];wide v=0;
        for(u j=begin;j<end;j++)key[j]=path(s,j,begin,end,h,mode);
        for(u i=begin;i<end;i++){
            u z=0;
            for(u j=i+1;j<end;j++){
                assert(key[i]!=key[j]);z+=key[j]<key[i];
            }
            v=v*(end-i)+z;
        }
        return v;
    }
    void unpack(u head,const Slot&s,u h=0,u mode=0){
        Tape tape;tape.put((head>>8<<3)|(head&7),27);
        k=tape.pull(1)?u(tape.pull(4)):16;
        assert(k>=10&&k<=16);
        for(u j=k;j<16;j++)tape.put(s.a[j]&0x3fffffff,30);
        t=!tape.pull(1)?2:!tape.pull(1)?3:4+u(tape.pull(4));
        assert(2<=t&&t<=k);
        auto desc=u(tape.pull(std::bit_width(shape_choices()-1)));
        u a=0,q=factor::choose(t+2,2),l=desc%q,r=desc/q;
        while(triangular(a+1)<=l)a++;
        num[1]=a;num[2]=l-triangular(a);
        assert(num[1]+num[2]<=t);
        num[3]=t-num[1]-num[2];
        offset[0]=0;offset[t]=k;
        u v=k-2;
        for(u j=t-1;j;j--){
            while(factor::choose(v,j)>r)v--;
            r-=factor::choose(v,j);
            offset[j]=v+1;
            if(j>1)v--;
        }
        assert(!r);
        wide extra=0;variants=1;
        for(u j=0;j<t;j++){
            len[j]=1+(j>=a)+(j>=a+num[2]);
            assert(offset[j]<offset[j+1]);
            extra+=pathrank(s,offset[j],offset[j+1],h,mode)*variants;
            variants*=fact(offset[j+1]-offset[j]);
        }
        // If no spill was needed, the new slot order was unrestricted.
        // Its high value need not fit the binary part of the product.
        u w=std::bit_width(variants)-1;
        tape.put(extra&((1ULL<<w)-1),w);
        prefix=t==2?0:u(tape.pull(2));assert(prefix<=2);
        c=u(tape.pull(prefix*8))<<(8*(3-prefix));
        for(u j=0;j<t;j++){
            u word=c;
            if(len[j]>prefix)word|=u(tape.pull((len[j]-prefix)*8))<<(8*(3-len[j]));
            literal[j]=word>>(8*(3-len[j]));
        }
        assert(tape.r<=tape.w);
    }
    Unit answer(u slot)const{
        assert(slot<k);
        u i=0;while(slot>=offset[i+1])i++;
        return {slot,len[i],literal[i]<<(8*(3-len[i]))};
    }
};
inline Unit decode(const Slot&s,u j,u line=0,u mode=0){
    auto h=s.header(),tag=h&255;
    if(tag>=248){
        Hidden g;g.unpack(h,s,line,mode);return g.answer(j);
    }
    auto key=Bin11::key(tag);
    if(key>=0)return Bin11::read(u(key),h,j);
    return Code::read(s,j);
}
}
namespace reorder{
struct Bind{
    BlockPlan p;
    Orders o;
    V<u> id,requested;
    V<std::array<wide,16>> digits;
    u active=0,bins=0,permuted=0,touched=0,spill=0,hidden=0;
    void solve(const Bytes&l,u primary,const Bytes&mask,Slot*table){
        u n=p.n=l.size();p.primary=primary;p.L=(n+15)/16;
        assert(0<n&&n<=900000&&mask.size()==(n+7)/8);
        p.psi.resize(n);p.d.assign(n,0);p.spell.resize(n);
        id.assign(n,~0u);
        std::array<u,256> histogram{};
        for(auto c:l)histogram[c]++;
        std::exclusive_scan(histogram.begin(),histogram.end(),histogram.begin(),0u);
        for(u j=0;j<n;j++)p.psi[histogram[l[j]]++]=j;
        auto keep=[&](u x){return (mask[x/8]>>(x%8))&1;};
        assert(primary<n&&keep(primary));p.k=0;
        for(u x=0;x<n;x++)if(keep(x)){
            u d=0,y=x,v=0;
            for(u j=1;j<=3;j++){
                y=p.psi[y];v=(v<<8)|l[y];
                if(!d&&keep(y))d=j;
            }
            assert(d);p.d[x]=d;p.spell[x]=v;p.k++;
        }
        digits.resize(p.L);requested.clear();
        active=bins=permuted=touched=spill=hidden=0;
        for(u i=0;i<p.L;i++){
            auto&line=table[i];line={};
            auto g=p.list(i);if(!g.k)continue;
            active++;g.order();
            for(u j=0;j<g.k;j++)id[g.a[j].id]=16*i+j;
            Code regular;
            if(regular.fit(g))regular.store(g,line);
            else if(Bin11::fit(g)){Bin11::write(g,line);bins++;}
            else{
                Hidden f;
                auto extra=f.write(g,line);
                f.split(extra,digits[i].data());requested.push_back(i);
                hidden+=g.k;
                auto need=f.explicit_bits(f.prefix);
                if(need>f.bits())spill+=need-f.bits();
            }
        }
        o.solve(p,requested);assert(o.q.size()==o.a.size());
        for(auto which:o.q){
            auto&s=o.a[which];
            auto g=p.list(s.line);g.order();
            auto a=s.begin,b=s.end;
            // If a pair maps to different target groups, their relative
            // slot order is final already. Pairs mapping into a common
            // group wait for its own choice before sorting.
            for(u j=a+1;j<b;j++){
                auto x=g.a[j];u q=j;
                while(q>a&&id[p.to(g.a[q-1].id)]>id[p.to(x.id)]){
                    g.a[q]=g.a[q-1];q--;
                }
                g.a[q]=x;
            }
            auto v=digits[s.line][s.number];
            for(u j=a;j<b;j++){
                auto base=fact(b-j-1);
                u offset=u(v/base);v%=base;
                assert(j+offset<b);
                u original=g.a[j+offset].id;
                permuted+=id[original]!=16*s.line+j;touched++;
                id[original]=16*s.line+j;
                for(u r=j+offset;r>j;r--)g.a[r]=g.a[r-1];
            }
            assert(!v);
        }
        for(u x=0;x<n;x++)if(p.d[x]){
            u slot=id[x],next=id[p.to(x)];
            assert(slot<n&&slot/16==x/16&&next<n);
            auto&v=table[x>>4].a[slot&15];
            assert(!(v&0x3fffffff));v|=next;
        }
    }
    void verify(const Slot*table)const{
        for(auto pos:o.q){
            auto&v=o.a[pos];
            assert(Hidden::rank(table[v.line],v.begin,v.end)==digits[v.line][v.number]);
        }
        Bytes taken(p.n,0);
        for(u x=0;x<p.n;x++)if(p.d[x]){
            auto j=id[x]&15;auto&s=table[x>>4];
            auto v=decode(s,j);
            assert(!taken[id[x]]++&&v.d==p.d[x]);
            assert(v.high(v.d)==p.spell[x]>>(8*(3-v.d)));
            assert((s.a[j]&0x3fffffff)==id[p.to(x)]);
        }
    }
};
}
