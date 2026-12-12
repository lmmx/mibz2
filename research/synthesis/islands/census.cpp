// Oracle, not acquisition. Use dense permutation and mark on a single lap.
#include "../diagonal/test.hpp"
#include <map>
#include <set>
namespace iso {
using namespace diag;
using Word=std::string;
struct Ledger {
    long long count=0, mass=0, empty=0, longest=0, small=0;
    std::set<Word> distinct;
    void add(const Word& w) {
        ++count; mass+=w.size(); empty+=w.empty();
        longest=std::max<long long>(w.size(),longest);
        small+=w.size()<=8;
        distinct.insert(w);
    }
    static long long trie(const std::set<Word>& d) {
        long long n=0;
        Word prev;
        for (auto& w:d) {
            n+=w.end()-std::mismatch(w.begin(),w.end(),prev.begin(),prev.end()).first;
            prev=w;
        }
        return n;
    }
    void show(){
        long long size=0;
        std::set<Word> rev;
        for (auto& w:distinct) {size+=w.size(); rev.emplace(w.rbegin(),w.rend());}
        std::cout<<','<<count<<','<<mass<<','<<empty<<','<<longest<<','<<small<<','<<distinct.size()<<','<<size<<','<<trie(distinct)<<','<<trie(rev);
    }
};
void census(int i,const Column& c,const Dense& d,int t,int k) {
    Bytes big(c.n,0);
    for (auto r:c.runs) if(r.len>t) std::fill_n(big.begin()+r.dest,r.len,1);
    int p=c.primary;
    Word l;
    Ledger literals,holes;
    Bytes deleted(c.n);
    int m=0;
    for (int a=0;a<c.n;) {
        if (!big[p]){
            l+=d.f[p];p=d.psi[p];++a;++m;
        }else{
            Word v;
            int j=p;
            while(a<c.n&&big[p]){v+=d.f[p]; p=d.psi[p]; ++a;}
            if(int(v.size())>=k){
                holes.add(v);literals.add(l);l.clear();
                for (int h=0;h<int(v.size());h++,j=d.psi[j])deleted[j]=1;
            }else l+=v;
        }
    }
    literals.add(l);
    // Count gaps on each of F and L ranks. Count the distinct partial
    // literal transitions by continuity of image (ignore letter aliases).
    int A=0,B=0,ai=-2,bi=-2;
    int on=0,old=-1,act=0,as=0,bs=0;
    auto incoming=d.psi;
    for(int x=0;x<c.n;x++)incoming[d.psi[x]]=x;
    for(int x=0;x<c.n;x++){
        if(deleted[x]){
            A+=ai+1!=x;
            ai=x;
        }
        if(deleted[incoming[x]]){
            B+=bi+1!=x;
            bi=x;
        }
        if(!deleted[x]) {
            act+=!on||old+1!=d.psi[x];
            old=d.psi[x];
            on=1;
        }else on=0;
        as+=!deleted[x]&&(deleted[incoming[x]]||x==c.primary);
        bs+=deleted[x]&&(!deleted[incoming[x]]||x==c.primary);
    }
    std::cout<<i<<','<<c.n<<','<<t<<','<<k<<','<<m<<','<<A<<','<<B<<','<<act<<','<<as<<','<<bs;
    literals.show(); holes.show();std::cout<<'\n';
}
}
int main(int argc,char**argv) {
    using namespace diag;
    std::cout<<"block,n,t,k,thin,Fg,Lg,literalPieces,literalStarts,holeStarts";
    for (const char* p:{"lit","hole"}) for(const char* s:{"Count","Mass","Empty","Longest","Small","Distinct","Store","Trie","Rev"})std::cout<<','<<p<<s;
    std::cout<<'\n';
    for(int i=0;i<(argc>=3?atoi(argv[2]):431);i++){
        auto c=read(stem(argv[1],i));
        Dense d(c);
        assert(d.period==c.n);
        for(int t:{16,8,4,1})for(int k:{1,4,8,16,32})
            iso::census(i,c,d,t,k);
    }
}
