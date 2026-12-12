#include "../diagonal/test.hpp"
#include <random>
#include <unordered_map>
using namespace diag;
using std::cout;
using State=std::array<int,6>;
using U=uint64_t;
const Bytes plain(9,214),other{214,214,218,218,218,218,218,218,214};
constexpr State alphabet={0,3,7,17,63,127};
struct Effect{
    State list,hist{};
    Bytes z;
    Effect(State a,const Bytes& code):list(a){
        assert(code.size()%3==0);
        for(int i=0;i<int(code.size());i+=3){
            int u=(code[i]<<16)|(code[i+1]<<8)|code[i+2];
            for(int j=21;j>=0;j-=3){
                int s=(u>>j)&7;assert(s>=2&&s<=6);
                int q=list[s-1];z.push_back(q);++hist[q];
                std::rotate(list.begin(),list.begin()+s-1,list.begin()+s);
            }
        }
    }
};
uint32_t table[256];
void prepare(){
    for(uint32_t i=0;i<256;i++){
        uint32_t x=i<<24;
        for(int b=0;b<8;b++)x=(x<<1)^((x>>31)*0x04c11db7U);
        table[i]=x;
    }
}
struct Value{uint32_t code;int len,first,hits;};
Value measure(const Bytes& text,int start,int n){
    uint32_t cur=~0u;
    int last=-1,count=0,len=n,first=-1,hits=0;
    for(int i=0;i<n;i++){
        int x=text[start+i];
        if(count==4){
            count=0;len+=x-1;
            if(first<0)first=i;
            ++hits;
            for(int j=0;j<x;j++)cur=(cur<<8)^table[(cur>>24)^last];
        }else{
            count=x==last?count+1:1;
            last=x;
            cur=(cur<<8)^table[(cur>>24)^x];
        }
    }
    return {~cur,count==4?-1:len,first,hits};
}
struct Network{
    int n,k;
    Bytes prefix,suffix;
    vector<int> seq[2],go;
    vector<Bytes> ink;
    State hist{},final;
    int lead;
    Network(int k,Bytes a,Bytes b):k(k),prefix(a),suffix(b) {
        State l={0,1,2,3,4,5};
        ink.resize(2);
        auto load=[&](Bytes p,Bytes q){
            Effect u(l,p),v(l,q);
            assert(u.hist==v.hist&&u.list==v.list);
            l=u.list;
            for(int j=0;j<6;j++)hist[j]+=u.hist[j];
            ink[0].insert(ink[0].end(),u.z.begin(),u.z.end());
            ink[1].insert(ink[1].end(),v.z.begin(),v.z.end());
        };
        load(a,a);lead=ink[0].size();
        for(int i=0;i<k;i++)load(plain,other);
        load(b,b);n=ink[0].size();final=l;
        for(int g=0;g<2;g++){
            State f{};std::partial_sum(hist.begin(),hist.end()-1,f.begin()+1);
            for(int v:ink[g])seq[g].push_back(f[v]++);
        }
        go=seq[0];
    }
    void change(unsigned plan,int j){
        int i=lead+j*24;
        std::copy_n(seq[(plan>>j)&1].data()+i,24,go.data()+i);
    }
    bool search(int cap){
        struct Old{unsigned plan;int len,first,hits;};
        vector<std::unordered_map<uint32_t,Old>> seen(n);
        Bytes text(2*n);
        vector<int> row(n);
        int good=0,valid=0,with=0;
        State first{};std::partial_sum(hist.begin(),hist.end()-1,first.begin()+1);
        Bytes F;
        for(int j=0;j<6;j++)F.insert(F.end(),hist[j],alphabet[j]);
        for(unsigned h=0;h<(1u<<k);h++){
            unsigned plan=h^(h>>1);
            if(h)change(plan,__builtin_ctz(h));
            int x=0,z=n;
            do{
                row[x]=z==n?0:z;
                x=go[x];text[--z]=F[x];
            }while(x!=0);
            if(z)continue;
            ++good;
            std::copy_n(text.begin(),n,text.begin()+n);
            for(int p=0;p<n;p++){
                auto t=measure(text,row[p],n);
                if(t.len<0)continue;
                ++valid;with+=t.hits!=0;
                auto a=seen[p].emplace(t.code,Old{plan,t.len,t.first,t.hits});
                if(a.second)continue;
                auto u=a.first->second;
                if(t.len==u.len||t.first==u.first)continue;
                cout<<"size "<<k<<" n "<<n<<" point "<<p<<" crc "<<t.code<<" index "<<h<<" primitive "<<good<<" valid "<<valid<<" edits "<<with<<"\n";
                cout<<"prefix";for(int j:prefix)cout<<" "<<j;cout<<"\nsuffix";for(int j:suffix)cout<<" "<<j;cout<<"\n";
                cout<<"first "<<u.plan<<" len "<<u.len<<" count "<<u.first<<" hits "<<u.hits<<"\n";
                cout<<"second "<<plan<<" len "<<t.len<<" count "<<t.first<<" hits "<<t.hits<<"\n";
                cout<<"hist";for(int v:hist)cout<<" "<<v;cout<<"\nexit";for(int v:final)cout<<" "<<v;cout<<"\n";
                return true;
            }
            if(valid>=cap)break;
        }
        std::cerr<<"primitive "<<good<<" valid "<<valid<<" edits "<<with<<"\n";
        return false;
    }
};
int main(int argc,char**argv) {
    prepare();std::mt19937 rng(3895910);
    for(int attempt=0;attempt<24;attempt++){
        Bytes a,b;
        // Common raw rank sequences perturb the interfaces without
        // changing any of the paired observations.
        auto add=[&](Bytes& z,int n){
            for(int i=0;i<n;i++){
                int v=0;
                for(int j=0;j<8;j++)v=(v<<3)|(2+rng()%5);
                for(int j:{16,8,0})z.push_back(v>>j);
            }
        };
        add(a,2);add(b,2);
        Network x(argc>1?atoi(argv[1]):23,a,b);
        if(x.search(6500000))return 0;
    }
    return 2;
}
