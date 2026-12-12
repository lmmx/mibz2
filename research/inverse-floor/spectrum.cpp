// All-rank spelling before the marked order. With -O3, keep assertions on.
#include <algorithm>
#include <array>
#include <cassert>
#include <chrono>
#include <cstdint>
#include <cstring>
#include <fstream>
#include <iostream>
#include <numeric>
#include <vector>
using namespace std;
using u=uint32_t;
using B=uint8_t;
template<class T> using V=vector<T>;
constexpr u NONE=~u(0);
struct Run{u x,y,w;B a;};
struct Ranks{
    V<Run> l;
    u n=0;
    explicit Ranks(const V<u>& packed){
        array<u,256> freq{};
        for(u w:packed){assert(w>>8);freq[B(w)]+=w>>8;}
        u total=0;
        for(auto &v:freq){u q=v;v=total;total+=q;}
        for(u word:packed){
            u w=word>>8;
            B a=B(word);
            l.push_back({n,freq[a],w,a});
            n+=w;freq[a]+=w;
        }
        assert(n==total&&n>0);
    }
};
struct Edge{u start,suffix;B letter;};
struct Level{
    V<u> lo; // prefix interval starts and n
    V<u> suffix; // previous-level interval after dropping the first byte
    V<B> spell;
    u size()const{return u(lo.size()-1);}
    void refine(const Ranks&r,const Level&prev,array<V<Edge>,256>&bucket){
        for(auto&v:bucket)v.clear();
        u v=0;
        for(auto [x,y,w,a]:r.l){
            auto&list=bucket[a];
            for(u p=x;p<x+w;){
                if(p==prev.lo[v+1])++v;
                assert(prev.lo[v]<=p&&p<prev.lo[v+1]);
                if(list.empty()||list.back().suffix!=v)list.push_back({y+(p-x),v,a});
                p=min(x+w,prev.lo[v+1]);
            }
        }
        lo.clear();suffix.clear();spell.clear();
        for(auto&list:bucket){
            for(auto e:list){
                lo.push_back(e.start);
                suffix.push_back(e.suffix);
                spell.push_back(e.letter);
            }
        }
        lo.push_back(r.n);
        assert(lo.front()==0&&size()>=prev.size()&&size()<=prev.size()+r.l.size()-1);
    }
};
struct Strip{
    u k=0,b=0,imbalance=0,components_balanced=0,vertices=0;
    V<u> lo,origin,ends;
    V<B> data;
    V<u> pair1,pair2;
    u n()const{return lo.back();}
    u size()const{return u(origin.size());}
    void construct(const Level&cur,const Level&prev,u width){
        k=width;lo=cur.lo;vertices=prev.size();
        u m=cur.size(),v=vertices;
        V<u> first(v+1),take(v),incoming(v);
        u s=0;
        for(u i=0;i<m;++i){
            if(lo[i]==prev.lo[s+1])first[++s]=i;
            assert(prev.lo[s]<=lo[i]&&lo[i]<prev.lo[s+1]);
            ++incoming[cur.suffix[i]];
        }
        assert(s+1==v);
        first[v]=m;
        take.assign(first.begin(),first.end()-1);
        V<u> starts;
        for(u i=0;i<v;i++){
            u out=first[i+1]-first[i], in=incoming[i];
            assert(out>0&&in>0);
            incoming[i]=in>out?in-out:0; // synthetic returns from this vertex
            if(out>in)starts.insert(starts.end(),out-in,i);
        }
        imbalance=starts.size();
        assert(imbalance<=m-v);
        origin.assign(m,NONE);
        V<pair<u,u>> stack;
        V<u> backwards;
        V<u> current;
        auto close=[&](){
            if(current.empty())return;
            b++;
            for(u i:current){
                assert(origin[i]==NONE);
                origin[i]=data.size();
                data.push_back(cur.spell[i]);
            }
            // The current suffix is forced on every outgoing continuation.
            u at=cur.suffix[current.back()];
            for(u j=1;j<k;j++){
                u e=first[at];data.push_back(cur.spell[e]);at=cur.suffix[e];
            }
            ends.push_back(data.size());
            current.clear();
        };
        auto tour=[&](u seed){
            stack.emplace_back(seed,NONE);
            backwards.clear();
            while(!stack.empty()){
                auto [a,e]=stack.back();
                if(a==v&&!starts.empty()){
                    u j=starts.back();starts.pop_back();stack.emplace_back(j,NONE);
                }else if(a<v&&take[a]<first[a+1]){
                    u i=take[a]++;
                    stack.emplace_back(cur.suffix[i],i);
                }else if(a<v&&incoming[a]){
                    --incoming[a];stack.emplace_back(v,NONE);
                }else{
                    stack.pop_back();
                    backwards.push_back(e);
                }
            }
            // Root sentinel and dummy edges separate genuine trails.
            for(auto it=backwards.rbegin();it!=backwards.rend();++it){
                if(*it==NONE)close();else current.push_back(*it);
            }
            close();
        };
        if(!starts.empty())tour(v);
        for(u i=0;i<v;i++)if(take[i]<first[i+1]){
            ++components_balanced;
            tour(i);
        }
        assert(b==imbalance+components_balanced&&data.size()==m+(k-1)*b);
        assert(find(origin.begin(),origin.end(),NONE)==origin.end());
    }
    void pairmap(const Strip&half,V<u>second){
        assert(half.k*2==k&&second.size()==size());
        pair2=move(second);
        pair1.resize(size());
        u v=0;
        for(u i=0;i<size();++i){
            if(lo[i]==half.lo[v+1])++v;
            assert(half.lo[v]<=lo[i]&&lo[i+1]<=half.lo[v+1]);
            pair1[i]=half.origin[v];
        }
    }
};
struct Collection{
    V<Strip> tables;
    explicit Collection(const V<u>&input){
        Ranks r(input);
        Level a,b;
        a.lo={0,r.n};
        array<V<Edge>,256> bucket;
        V<u> carried;
        for(u j=1;j<=32;j++){
            b.refine(r,a,bucket);
            if(!carried.empty()){
                V<u> tail(b.size());
                for(u i=0;i<b.size();i++)tail[i]=carried[b.suffix[i]];
                carried=move(tail);
            }
            if(j==4||j==8||j==16||j==32){
                Strip c;
                c.construct(b,a,j);
                if(!tables.empty())c.pairmap(tables.back(),move(carried));
                carried=c.origin;
                tables.push_back(move(c));
            }
            swap(a,b);
        }
    }
};
// Independent verification and statistics. No access by the constructor.
struct Validation{
    V<u> successor;
    V<B> F;
    explicit Validation(const V<u>&packed){
        V<B> l;
        for(u code:packed)l.insert(l.end(),code>>8,B(code));
        array<u,256> base{};
        for(B a:l)++base[a];
        u k=0;for(auto&x:base){u d=x;x=k;k+=d;}
        successor.resize(k);F.resize(k);
        for(u i=0;i<k;i++){
            u j=base[l[i]]++;
            successor[j]=i;F[j]=l[i];
        }
    }
    void verify(const Collection&c,u block,u runs,uint64_t ns)const{
        u n=F.size();
        V<array<B,32>> words(n);
        for(u i=0;i<n;i++){
            u x=i;
            for(B&b:words[i]){b=F[x];x=successor[x];}
        }
        const Strip*h=nullptr;
        for(auto&v:c.tables){
            u m=v.size(),k=v.k;
            assert(v.n()==n);
            u same=0,predict=0,forced=0,multi=0,ambiguous=0,idx=0;
            for(u i=0;i<m;i++){
                u p=v.origin[i];
                assert(p+k<=v.data.size());
                const B*w=v.data.data()+p;
                if(i>0)assert(memcmp(v.data.data()+v.origin[i-1],w,k)<0);
                for(u q=v.lo[i];q<v.lo[i+1];q++)assert(memcmp(w,words[q].data(),k)==0);
                if(h){
                    u a=v.pair1[i],b=v.pair2[i];
                    assert(!memcmp(w,h->data.data()+a,k/2));
                    assert(!memcmp(w+k/2,h->data.data()+b,k/2));
                    if(v.lo[i]==h->lo[idx+1])++idx;
                    auto end=upper_bound(h->ends.begin(),h->ends.end(),a);
                    assert(end!=h->ends.end());
                    u count=v.lo[i+1]-v.lo[i];
                    if(a+k<=*end&&!memcmp(w,h->data.data()+a,k)){
                        same+=count;predict++;
                    }
                    if(v.lo[i]==h->lo[idx]&&v.lo[i+1]==h->lo[idx+1])forced+=count;
                    else {ambiguous+=count;if(v.lo[i]==h->lo[idx])++multi;}
                }
            }
            assert(v.b<=max(u(1),runs-1)||v.components_balanced>1);
            if(block){
                cout<<block<<'\t'<<n<<'\t'<<runs<<'\t'<<k<<'\t'<<v.vertices<<'\t'<<m<<'\t'<<v.imbalance<<'\t'<<v.components_balanced<<'\t'<<v.b<<'\t'<<v.data.size()<<'\t'<<(h?h->data.size():0)<<'\t'<<forced<<'\t'<<ambiguous<<'\t'<<multi<<'\t'<<predict<<'\t'<<same<<'\t'<<ns<<'\n';
            }
            h=&v;
        }
    }
};
u read32(istream& f){u w;f.read((char*)&w,4);assert(f.good());return w;}
int main(int argc,char**argv){
    for(u n=1;n<=10;n++)for(u z=0;z<(1u<<n);z++){
        V<u> input;
        for(u i=0;i<n;i++){
            B bit=(z>>i)&1;
            if(!input.empty()&&B(input.back())==bit)input.back()+=256;
            else input.push_back(256+bit);
        }
        Collection c(input);Validation v(input);
        v.verify(c,0,input.size(),0);
    }
    cerr<<"binary last columns through 10 passed at every rank\n";
    if(argc==1)return 0;
    assert(argc==3);
    ifstream in(argv[1],ios::binary),truth(argv[2],ios::binary);
    assert(in&&truth);
    u nblocks=0;
    cout<<"block\tn\tr\tk\tvertices\td\timbalance\tbalanced\ttrails\tflat\thalf\tforced\tambiguous\tmulti\tcontig_classes\tcontig_mass\tbuild_ns\n";
    while(in.peek()!=EOF){
        u r=read32(in);
        V<u> input(r);
        in.read((char*)input.data(),4*r);assert(in.good());
        auto before=chrono::steady_clock::now();
        Collection c(input);
        uint64_t ns=chrono::duration_cast<chrono::nanoseconds>(chrono::steady_clock::now()-before).count();
        Validation v(input);
        u p=read32(truth);
        V<B> raw(v.F.size());
        truth.read((char*)raw.data(),raw.size());assert(truth.good());
        for(B z:raw){assert(v.F[p]==z);p=v.successor[p];}
        v.verify(c,++nblocks,r,ns);
    }
    assert(nblocks==431&&truth.peek()==EOF);
    cerr<<nblocks<<" blocks checked\n";
    return 0;
}
