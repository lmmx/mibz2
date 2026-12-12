#pragma once
#include "extremes.hpp"
namespace sandwich{
using namespace extremes;
// 0 for permanently assigned, 1 for permanently out, 2 free.
struct Bracket{
    // child and right are variable indices + 1, or zero.
    // negative adjacent positions outside, positive inside.
    struct Term{u rank,child=0,right=0;int bias=0;};
    struct Frame{
        u block=0,m=0,lo=0,hi=0,fine=0,coarse=0;
        u ones=0,unary=0,due=0;
    };
    Frame f;
    V<Term> terms;
    V<u> cross;
    Bytes status;
    void inspect(u i,const Block&z,const Lap&l,const Widths&w,const Dual&d,const Lattice&low,const Dual::Audit&v){
        f={};f.block=i;status.assign(z.n,0);terms.clear();cross.assign(z.n,0);
        for(u x=d.a;x<z.n;x++){
            if(w.budget[x]<=1||low.side[x]){
                status[x]=1;
                if(low.side[x]){
                    assert(d.row[x].depth);f.lo++;
                }
            }else if(d.row[x].depth){
                status[x]=2;
                cross[x]=terms.size()+1;
                terms.push_back({x});
            }
        }
        f.m=terms.size();f.hi=v.removed;
        assert(f.lo+f.m==f.hi);
        f.coarse=v.cuts;
        auto before=[&](u x){return status[x]==1;};
        for(u x=d.a;x<z.n;x++){
            auto p=l.psi[x];
            if(!before(x))assert(!before(p));
            if(x>d.a&&z.l[x-1]==z.l[x]&&before(x)!=before(x-1))f.fine++;
        }
        int balance=0;
        for(auto&t:terms){
            auto x=t.rank;
            auto q=d.row[x].child;
            if(q!=Dual::nil){
                assert(status[q]!=0);
                t.child=cross[q];
            }
            auto add=[&](u y){
                if(status[y]==2){
                    if(y==x+1)t.right=cross[y];
                }else t.bias+=status[y]==0?1:-1;
            };
            if(x>d.a&&z.l[x-1]==z.l[x])add(x-1);
            if(x+1<z.n&&z.l[x+1]==z.l[x])add(x+1);
            balance+=t.bias;
            f.due+=t.child!=0;f.ones+=t.right!=0;f.unary+=t.bias!=0;
        }
        assert(int(f.fine)+balance==int(f.coarse));
    }
    void save(std::ofstream&file)const{
        file.write((const char*)&f,sizeof f);file.write((const char*)terms.data(),terms.size()*sizeof(Term));assert(file);
    }
    void read(std::ifstream&file){
        file.read((char*)&f,sizeof f);terms.resize(f.m);file.read((char*)terms.data(),terms.size()*sizeof(Term));assert(file);
    }
};
}
