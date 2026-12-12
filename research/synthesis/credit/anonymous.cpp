#include "../lengths/source.hpp"
using namespace codeword;
// Replace each subtree with the same (role, depth) at every leaf by a
// direct leaf. The action sees neither rank nor MTF state.
struct Decision {int go[2]{-1,-1};int role=-1,len=0;};
struct Test {
    vector<Decision> nodes{Decision{}};
    void collapse(int i){
        int l=nodes[i].go[0],r=nodes[i].go[1];
        if(l>=0)collapse(l);
        if(r>=0)collapse(r);
        if(l>=0&&r>=0&&nodes[l].role>=0&&nodes[l].role==nodes[r].role&&nodes[l].len==nodes[r].len){
            nodes[i].role=nodes[l].role;nodes[i].len=nodes[l].len;
        }
    }
    Test(const Tree& t){
        for(int i=0;i<=t.end();i++){
            int y=0;
            for(int d=t.lengths[i]-1;d>=0;d--){
                int b=(t.codes[i]>>d)&1;
                if(nodes[y].go[b]<0){
                    nodes[y].go[b]=nodes.size();
                    nodes.push_back({});
                }
                y=nodes[y].go[b];
            }
            nodes[y].role=i==t.end()?3:std::min(i,2);
            nodes[y].len=t.lengths[i];
        }
        collapse(0);
    }
    Decision take(const Block& u,int bit,int& seen)const{
        int i=0;
        while(nodes.at(i).role<0){
            i=nodes[i].go[u.prefix(bit++,1)];
            ++seen;
        }
        return nodes[i];
    }
};
struct Answer{int n,syms,end,seen;};
Answer stop(const Block& u,int begin){
    vector<Test> g;for(auto& a:u.trees)g.emplace_back(a);
    int seen=0,count=0,bit=begin,n=0,power=1;
    for(auto t:u.which)for(int j=0;j<50;j++){
        auto a=g[t].take(u,bit,seen);
        bit+=a.len;count++;
        if(a.role==3)return {n,count,bit,seen};
        if(a.role<2){
            if(power>900000)throw Incomplete{};
            n+=power*(1+a.role);power*=2;
        }else{
            n++;power=1;
        }
        if(n>900000)throw Incomplete{};
    }
    throw Incomplete{};
}
int main(int ac,char**av){
    assert(ac==2);
    int blocks=0,seen=0,bits=0,rows=0,syms=0;
    for(int i=0;i<431;i++){
        Block b(av[1],i);if(b.which.size()>20)continue;
        Answer e=stop(b,b.pos.front());
        assert(e.end==b.pos.back()&&e.syms==int(b.code.size())&&e.n==read(stem(av[1],i)).n);
        int max=e.n+(e.n/5)*std::max(0,int(b.alpha.back())-1);
        assert(max<=32768&&max>=int(file(stem(av[1],i)+".block").size())-4);
        blocks++;seen+=e.seen;bits+=e.end-b.pos.front();rows+=e.n;syms+=e.syms;
    }
    std::cout<<"small "<<blocks<<" bits "<<bits<<" tests "<<seen<<" rows "<<rows<<" symbols "<<syms<<"\n";
}
