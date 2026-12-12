#include "tiles.hpp"
#include <valgrind/callgrind.h>
using namespace tiles;
#define PHASE __attribute__((noinline,noclone))
// Cut both arms at the same raw events. Include all mask allocation,
// relative ranks, primary repair, final histogram and heavy indexing.
PHASE Layout parallel(const Raw& a,const Bytes& abc,int target){
    State d(abc);d.run(a,target);return std::move(d.h);
}
PHASE Layout direct(const Raw& a,const Bytes& abc,int target){
    State d({});auto& h=d.h;
    Bytes stack=abc;
    for(int i=0;i<int(a.rank.size());i++){
        int r=a.rank[i],w=a.width[i],b=stack[r];
        std::memmove(stack.data()+1,stack.data(),r);
        stack[0]=b;
        int& count=h.counts[b];int& m=h.at[b+1];
        bool mark=h.n<=target&&target<h.n+w;
        auto emit=[&](int k){d.merge(b,h.m,m,low(k));h.m+=k;m+=k;};
        if(w<=16){
            if(mark)h.root=h.m+target-h.n;
            emit(w);
        }else if(mark){
            int j=target-h.n;
            if(j)h.g.thick.push_back({h.n,count,j,b});
            h.root=h.m;emit(1);
            if(j+1<w)h.g.thick.push_back({target+1,count+j+1,w-j-1,b});
        }else h.g.thick.push_back({h.n,count,w,b});
        count+=w;h.n+=w;
    }
    d.b.marks=1;d.b.projections=h.m;d.seal(a.n);
    return std::move(d.h);
}
PHASE bool same(const Layout& u,const Layout& v){
    if(u.n!=v.n||u.m!=v.m||u.root!=v.root||u.at!=v.at||u.counts!=v.counts||
       u.g.order!=v.g.order||u.origin!=v.origin||u.g.thick.size()!=v.g.thick.size())return false;
    for(int i=0;i<int(u.g.thick.size());i++){
        auto a=u.g.thick[i],b=v.g.thick[i];
        if(a.l!=b.l||a.f!=b.f||a.a!=b.a||a.w!=b.w)return false;
    }
    for(int i=0;i<256;i++){
        if(u.queue[i].size()!=v.queue[i].size())return false;
        if(u.queue[i].empty())continue;
        auto& a=u.queue[i][0];auto& b=v.queue[i][0];
        if(a.length!=b.length||a.data.size()!=b.data.size())return false;
        for(int j=0;j<int(a.data.size());j++){
            auto x=a.data[j],y=b.data[j];
            if(x.tile!=y.tile||x.prior!=y.prior||x.bits!=y.bits)return false;
        }
    }
    return true;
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
            auto t=Tape::load(stem(argv[1],i));Raw a(t);
            if(a.n<500000)continue;
            out.write((char*)&t.p,4);out.write((char*)&a.n,4);
            save_vec(out,t.alphabet);save_vec(out,a.rank);save_vec(out,a.width);++k;
        }
        return out&&k==233?0:1;
    }
    if(argc!=2)return 2;
    std::ifstream in(argv[1],std::ios::binary);
    long long n=0,m=0,z=0;
    for(;;){
        Bytes abc;Raw a;int target;
        if(!in.read((char*)&target,4))break;
        in.read((char*)&a.n,4);
        read_vec(in,abc);read_vec(in,a.rank);read_vec(in,a.width);
        if(!in)return 3;
        CALLGRIND_TOGGLE_COLLECT;
        auto u=parallel(a,abc,target);
        auto v=direct(a,abc,target);
        CALLGRIND_TOGGLE_COLLECT;
        if(!same(u,v))return 4;
        ++k;n+=u.n;m+=u.m;z+=u.g.thick.size();
    }
    std::cout<<k<<' '<<n<<' '<<m<<' '<<z<<'\n';
    return k==233?0:5;
}
