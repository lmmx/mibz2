#include "states.hpp"
using namespace acts;
using std::cout;
using U=uint64_t;
int pc(U a){return __builtin_popcountll(a);}
struct Maps {
    U col[64][2]{};
    int n;U all;
    explicit Maps(const Trie::Result& g):n(g.size()),all((U(1)<<n)-1){
        assert(n<=63);
        for(int i=0;i<n;i++)for(int b=0;b<2;b++){
            int j=g.arcs[i][b];
            col[i][b]=U(1)<<(j>=0?j:n-1);
        }
    }
    U act(U m,int b)const{
        U y=0;
        while(m){int i=__builtin_ctzll(m);y|=col[i][b];m&=m-1;}
        return y;
    }
    // Stop when a suffix already suffices. Recompute by prepending.
    U reach(int x,int l)const{
        U m=all;
        while(l)m=act(m,(x>>--l)&1);
        return m;
    }
};
int main(int argc,char **argv) {
    if(argc!=2)return 1;
    cout<<"block,table,kind,bits,depth,maxrank,over16,over8,sum,h1,h2,h4,h8,h16\n";
    for(int block=0;block<431;++block) {
        Block b(argv[1],block);
        for(int id:std::set<int>(b.which.begin(),b.which.end())){
            auto& t=b.trees[id];Trie a(t);
            int bits=0;
            b.runs([&](const Tree& u,int i,int j){if(&u==&t)bits+=b.pos[j]-b.pos[i];});
            for(int k=0;k<=2;++k){
                auto r=a.reduce([&](int i){return k==0?0:i==t.end()?3:k==1?0:std::min(2,i);});
                Maps p(r);
                vector<U> nodes={p.all};
                for(int d=0;d<=11;++d){
                    int hi=0,h16=0,h8=0,sum=0;
                    std::set<U> uniq;
                    for(U x:nodes){
                        int n=pc(x);
                        hi=std::max(hi,n);h16+=n>16;h8+=n>8;sum+=n;uniq.insert(x);
                    }
                    cout<<block<<","<<id<<","<<k<<","<<bits<<","<<d<<","<<hi<<","<<h16<<","<<h8<<","<<sum;
                    for(int h:{1,2,4,8,16}){
                        std::set<U> y;for(auto x:uniq)if(pc(x)<=h)y.insert(x);
                        cout<<","<<y.size();
                    }
                    cout<<"\n";
                    vector<U> next;
                    next.reserve(2*nodes.size());
                    for(auto x:nodes)for(int m=0;m<2;++m)next.push_back(p.act(x,m));
                    nodes.swap(next);
                }
            }
        }
    }
}
