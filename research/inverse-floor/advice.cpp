// Immutable attributes versus a level assigned during formation.
#include <algorithm>
#include <array>
#include <bit>
#include <cassert>
#include <cstdint>
#include <fstream>
#include <iostream>
#include <numeric>
#include <vector>
using u=std::uint32_t;
using Key=std::array<u,4>;
template<class T>using V=std::vector<T>;
using Edge=std::array<u,2>;
struct Pattern{u w,m,n,z,x,h;};
constexpr u nil=~0u;
constexpr const char* names[]={"Width","Raw","WithZero","WN","WMN","WNX","WMNX","Monotone","Actual"};
Key key(Pattern v,u p,u i){
    auto [w,m,n,z,x,h]=v;
    switch(p){
    case 0:return {nil-w};
    case 1:return {m};
    case 2:return {n,z};
    case 3:case 7:return {nil-w,n};
    case 4:return {nil-w,m,n};
    case 5:return {nil-w,n,x};
    case 6:return {nil-w,m,n,x};
    case 8:return {i};
    default:assert(false);return {};
    }
}
template<class T>void read(std::istream&f,T&x){
    f.read((char*)&x,sizeof(x));assert(f);
}
void vec(std::istream&f,auto&v){
    u size;read(f,size);v.resize(size);
    if(size)f.read((char*)v.data(),size*sizeof(v[0]));
    assert(f);
}
struct Result{
    u classes=0,height=0;
    u start=0,lo=0,to=0,from=0,prev=nil;
    bool gap=false;
};
struct Graph{
    V<Pattern> a;V<Edge> e;
    V<u> by,first,order;
    u top=0,row=0;
    void append(const Graph&g){
        u n=a.size();a.insert(a.end(),g.a.begin(),g.a.end());
        for(auto [x,y]:g.e)e.push_back({n+x,n+y});
    }
    void prepare(){
        first.assign(a.size()+1,0);top=row=0;
        by.resize(e.size());
        for(auto v:a){top=std::max(top,v.n);row=std::max(row,v.w);}
        for(auto [i,j]:e)first[i+1]++;
        std::partial_sum(first.begin(),first.end(),first.begin());
        auto p=first;
        for(auto [i,j]:e)by[p[i]++]=j;
        order.resize(a.size());std::iota(order.begin(),order.end(),0u);
    }
    // Independent recurrence on the rectangular envelope, letting
    // all cells inherit final values from wider and shorter neighbours.
    u grid()const{
        V<V<u>> at(row+1);
        for(u i=0;i<a.size();i++)at[a[i].w].push_back(i);
        V<u> levels(a.size(),1),line(top+1);
        for(u w=row;w;w--){
            for(u i:at[w])line[a[i].n]=std::max(line[a[i].n],levels[i]);
            u last=0;
            for(auto&v:line){last=std::max(last,v);v=last;}
            for(u i:at[w]){
                u h=line[a[i].n];
                for(u k=first[i];k<first[i+1];k++){
                    u j=by[k];levels[j]=std::max(levels[j],h+1);
                }
            }
        }
        return line.back();
    }
    Result solve(u p,u mode,std::ofstream* proof){
        V<Key> nameset;
        for(u i=0;i<a.size();i++)nameset.push_back(key(a[i],p,i));
        std::sort(order.begin(),order.end(),[&](u i,u j){
            return nameset[i]!=nameset[j]?nameset[i]<nameset[j]:i<j;
        });
        V<Result> r;V<u> loc(a.size());
        for(u q=0;q<order.size();q++){
            u i=order[q];
            if(!q||nameset[i]!=nameset[order[q-1]])r.push_back({0,1,i,q});
            loc[i]=r.size()-1;
        }
        u topclass=nil;
        V<u> sky(top+1,nil);
        auto better=[&](u a,u b){return a==nil||(b!=nil&&r[a].height<r[b].height)?b:a;};
        for(u c=0;c<r.size();c++){
            auto&v=r[c];auto t=v.start;
            if(p==7){
                u up=nil;
                for(u j=a[t].n;j;j&=j-1)up=better(up,sky[j]);
                if(up!=nil&&v.height<r[up].height){
                    v.height=r[up].height;v.prev=up;v.gap=true;
                    v.from=r[up].start;v.to=t;
                }
                for(u j=a[t].n;j<=top;j+=j&-j)sky[j]=better(sky[j],c);
            }
            auto end=c+1<r.size()?r[c+1].lo:u(order.size());
            for(u q=v.lo;q<end;q++){
                auto i=order[q];assert(loc[i]==c);
                if(p==8)assert(v.height==a[i].h);
                for(u k=first[i];k<first[i+1];k++){
                    auto j=by[k],d=loc[j];assert(c<d);
                    auto&z=r[d];
                    if(z.height<=v.height){
                        z.height=v.height+1;z.from=i;z.to=j;z.prev=c;
                    }
                }
            }
            topclass=better(topclass,c);
        }
        for(auto [x,y]:e)assert(r[loc[x]].height<r[loc[y]].height);
        if(proof&&topclass!=nil){
            u h=1;
            for(u c=topclass;r[c].prev!=nil;c=r[c].prev){
                auto v=r[c];Pattern i=a[v.from],j=a[v.to];
                assert(loc[v.from]==v.prev&&loc[v.to]==c);
                if(v.gap)assert(i.w>=j.w&&i.n<=j.n&&p==7);
                else{
                    assert(std::find(by.begin()+first[v.from],by.begin()+first[v.from+1],v.to)!=by.begin()+first[v.from+1]);
                    h++;
                }
                assert(r[v.prev].height+!v.gap==v.height);
                *proof<<mode<<'\t'<<names[p]<<'\t'<<v.height<<'\t'<<v.gap;
                for(auto x:{v.from,v.to}){
                    *proof<<'\t'<<x;
                    auto v=a[x];
                    for(u q:{v.w,v.m,v.n,v.z,v.x})*proof<<'\t'<<q;
                }
                *proof<<'\n';
            }
            assert(h==r[topclass].height);
        }
        return {u(r.size()),topclass==nil?0:r[topclass].height};
    }
    void run(u i,u mode,std::ofstream*proof){
        prepare();u height=0;
        for(u p=0;p<std::size(names);p++){
            auto q=solve(p,mode,proof);
            if(p==7&&(proof||a.size()<=100||i%11==3))assert(q.height==grid());
            if(p==3)height=q.height;
            if(p==7)assert(height<=q.height);
            std::cout<<i<<'\t'<<mode<<'\t'<<names[p]<<'\t'<<a.size()<<'\t'<<e.size()
                <<'\t'<<q.classes<<'\t'<<q.height<<'\n';
        }
    }
};
#ifndef ADVICE_NO_MAIN
int main(int argc,char**argv){
    assert(argc==3);std::ifstream src(argv[1],std::ios::binary);
    std::ofstream proof(argv[2]);assert(src&&proof);
    Graph g[4],b;
    proof<<"mode\tkey\theight\tinherit\tfrom\tw1\tm1\tn1\tz1\tx1\tto\tw2\tm2\tn2\tz2\tx2\n";
    std::cout<<"block\tmode\tkey\tnodes\tedges\tclasses\theight\n";
    for(u j=0;j<431;j++)for(u k=0;k<3;k++){
        u i,m;read(src,i);read(src,m);assert(j==i&&k==m);
        vec(src,b.a);vec(src,b.e);b.run(i,m,nullptr);g[m].append(b);g[3].append(b);
    }
    assert(src.peek()==-1);
    for(u i=0;i<4;i++)g[i].run(431,i,&proof);
}
#endif
