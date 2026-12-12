#include "ends.hpp"
#include <valgrind/callgrind.h>
using namespace towers;
// Diagnostic begins with raw heavy wires in both orders, the two lists
// of holes, and nothing from either induced grammar. Both results leave
// a Spine with the same per-band spelling contract, subject to a release
// of the unneeded construction workspace. No thin handler is timed here.
#define PHASE __attribute__((noinline,noclone))
PHASE Spine ends(const Atlas& g){
    Ends d(g);if(!d.good)std::abort();
    return std::move(d.s);
}
PHASE Spine splice(const Atlas& g){
    Spine s;if(!s.build(g))std::abort();
    return s;
}
PHASE bool verify(const Spine& s,const Chart& oracle){
    int count=0;
    vector<int> st;
    for(int i=s.head;i>=0;i=s.nodes[i].next[0]){
        auto t=s.nodes[i];auto o=oracle.b.at(count++);
        if(t.w!=o.w||t.prev[1]!=o.x||s.rules[t.id].len!=o.n)return false;
        int j=o.s;
        if(t.id)st.push_back(t.id);
        while(!st.empty()){
            int u=st.back();st.pop_back();
            if(u<=256){if(oracle.bytes[j++]!=u-1)return false;}
            else{st.push_back(s.rules[u].l);st.push_back(s.rules[u].r);}
        }
        if(j!=o.s+o.n)return false;
    }
    return count==int(oracle.b.size());
}
template<class T> void read_vec(std::istream& in,vector<T>& v){
    uint32_t n;in.read((char*)&n,sizeof(n));v.resize(n);
    if(n)in.read((char*)v.data(),n*sizeof(T));
}
template<class T> void save_vec(std::ostream& f,const vector<T>& v){
    uint32_t n=v.size();f.write((const char*)&n,sizeof(n));
    if(n)f.write((const char*)v.data(),n*sizeof(T));
}
int main(int argc,char**argv){
    int k=0;
    if(argc==3){
        std::ofstream out(argv[2],std::ios::binary);
        for(int i=0;i<431;i++){
            auto t=Tape::load(stem(argv[1],i));Sizes b;Layout l(t,4096,b,true);
            if(l.n<500000)continue;
            out.write((char*)&l.g.n,4);out.write((char*)&l.g.ports,4);
            save_vec(out,l.g.thick);save_vec(out,l.g.order);
            for(auto& v:l.g.gap)save_vec(out,v);
            ++k;
        }
        if(!out||k!=233)return 1;
        return 0;
    }
    if(argc!=2)return 2;
    std::ifstream in(argv[1],std::ios::binary);
    long long orig=0,v=0,w=0,len=0,n=0;
    for(;;){
        Atlas g;
        if(!in.read((char*)&g.n,4))break;
        in.read((char*)&g.ports,4);
        read_vec(in,g.thick);read_vec(in,g.order);
        for(auto& a:g.gap)read_vec(in,a);
        if(!in)return 3;
        CALLGRIND_TOGGLE_COLLECT;
        Spine a=ends(g);
        Spine b=splice(g);
        CALLGRIND_TOGGLE_COLLECT;
        Chart o(g);
        if(!verify(a,o)||!verify(b,o))return 4;
        orig+=g.thick.size();v+=a.steps;w+=b.steps;n+=o.b.size();len+=o.bytes.size();
        ++k;
    }
    std::cout<<k<<' '<<orig<<' '<<n<<' '<<len<<' '<<v<<' '<<w<<'\n';
    return k==233?0:5;
}
