#define ADVICE_NO_MAIN
#include "advice.cpp"
#include <tuple>
using Byte=std::uint8_t;
constexpr u W=12;
using Map=std::array<u,W>;
static u reverse(u x){
    // Reverse the 20 useful bits so each residue is contiguous.
    u y=0;
    for(u j=0;j<20;j++){y=2*y+(x&1);x>>=1;}
    assert(!x);return y;
}
struct In:Graph{
    V<u> ids,rank,lower,upper,tops;
    V<Edge> sparse;
    V<Byte> distance;
    u k=0,worst=0,layouts=0;
    void index(){
        prepare();
        rank.resize(a.size());ids.resize(a.size());k=0;
        for(u i=0;i<a.size();i++)rank[i]=reverse(a[i].x);
        std::sort(order.begin(),order.end(),[&](u i,u j){
            return Key{nil-a[i].w,a[i].n,rank[i],i}<Key{nil-a[j].w,a[j].n,rank[j],j};
        });
        for(u j=0;j<a.size();j++){
            auto i=order[j];
            if(j){
                auto t=order[j-1];
                if(a[t].w!=a[i].w||a[t].n!=a[i].n)k++;
            }
            ids[i]=k;worst=std::max(worst,a[i].h);
        }
        k++;assert(worst<W);
        tops.assign(a.size(),1);
        for(u j=a.size();j>0;){
            --j;
            for(u l=first[j];l<first[j+1];l++){
                u v=by[l];
                assert(j<v&&ids[j]<ids[v]);
                tops[j]=std::max(tops[j],tops[v]+1);
            }
            assert(tops[j]+a[j].h<=1+worst);
        }
        for(auto [i,j]:e)sparse.push_back({W*ids[i]+a[i].h,W*ids[j]+a[j].h});
        std::sort(sparse.begin(),sparse.end());
        sparse.erase(std::unique(sparse.begin(),sparse.end()),sparse.end());
    }
    // Optimal schedule if arbitrary equal advice for equal (w,n,h-class).
    u count(const Map&t,V<u>*actual=nullptr){
        distance.assign(k*W,1);
        u high=1;
        for(auto [i,j]:sparse){
            auto d=1u+distance[i-i%W+t[i%W]];
            auto&q=distance[j-j%W+t[j%W]];
            q=std::max(u(q),d);high=std::max(high,d);
        }
        if(actual){
            actual->resize(a.size());
            for(u i=0;i<a.size();i++)(*actual)[i]=distance[ids[i]*W+t[a[i].h]];
            for(auto [i,j]:e)assert((*actual)[i]<(*actual)[j]);
        }
        return high;
    }
    void split(u m){
        std::array<u,W> best{},chosen{},tags{};
        best.fill(nil);
        for(u mask=0;mask<(1u<<(worst-1));mask++){
            Map x{};u last=0;
            for(u h=1;h<=worst;h++){
                x[h]=last;
                if((mask>>(h-1))&1)last++;
            }
            u t=last+1,h=count(x);
            if(h<best[t]){best[t]=h;chosen[t]=mask;}
            std::cout<<m<<"\tsplit\t"<<t<<'\t'<<mask<<'\t'<<h<<"\t0\t0\n";
        }
        for(u t=1;t<=worst;t++){
            Map x{};
            for(u j=1;j<=worst;j++)x[j]=j%t;
            u h=count(x);
            std::cout<<m<<"\tmod\t"<<t<<"\t0\t"<<h<<"\t0\t0\n";
            if(h<best[t]){tags[t]=1;best[t]=h;}
        }
        for(u t=1;t<=worst;t++){
            Map x{};u last=0;
            for(u j=1;j<=worst;j++){
                x[j]=tags[t]?j%t:last;
                last+=(chosen[t]>>(j-1))&1;
            }
            V<u> actual;
            assert(best[t]==count(x,&actual));
            V<u> options(k);u total=0,vary=0;
            for(u i=0;i<a.size();i++){
                assert(actual[i]<=32);
                options[ids[i]]|=1u<<(actual[i]-1);
            }
            V<u> tall(k*32);
            for(u i=0;i<a.size();i++)tall[ids[i]*32+actual[i]-1]++;
            for(u c=0;c<k;c++){
                total+=std::popcount(options[c])>1;
                u size=0,max=0;
                for(u j=0;j<32;j++){u n=tall[c*32+j];size+=n;max=std::max(n,max);}
                vary+=size-max;
            }
            std::cout<<m<<"\tbest\t"<<t<<'\t'<<(tags[t]?nil:chosen[t])<<'\t'<<best[t]<<'\t'<<total<<'\t'<<vary<<'\n';
        }
    }
    void land(u m){
        V<u> loc(a.size()),time;
        for(u b=0;b<=20;b++){
            u classes=0;
            for(u at=0;at<a.size();at++){
                u i=order[at];
                if(at){
                    u j=order[at-1];
                    if(ids[i]!=ids[j]||((a[i].x^a[j].x)&((1u<<b)-1)))classes++;
                }
                loc[i]=classes;
            }
            time.assign(++classes,1);
            for(auto i:order){
                auto h=time[loc[i]];
                for(u j=first[i];j<first[i+1];j++){
                    u q=loc[by[j]];assert(q>loc[i]);time[q]=std::max(time[q],h+1);
                }
            }
            for(auto [i,j]:e)assert(time[loc[i]]<time[loc[j]]);
            std::cout<<m<<"\tland\t"<<b<<"\t0\t"<<*std::max_element(time.begin(),time.end())<<'\t'<<classes<<"\t0\n";
        }
    }
    void windows(u m,u limit){
        V<std::array<u,17>> left(k);
        for(u i=0;i<a.size();i++){
            auto&v=left[ids[i]][limit+1-tops[i]];v=std::max(v,a[i].h);
        }
        u largest=0,forced=0,extras=0;
        for(auto&v:left){
            u hits=0,cur=0;
            for(u j=1;j<=limit;j++)if(cur<v[j]){cur=j;hits++;}
            assert(hits);largest=std::max(largest,hits);
            forced+=hits>1;extras+=hits-1;
        }
        std::cout<<m<<"\twindow\t"<<largest<<"\t0\t"<<limit<<'\t'<<forced<<'\t'<<extras<<'\n';
    }
    void solve(u m){
        index();land(m);split(m);
        for(u l=worst;l<=16;l++)windows(m,l);
    }
};
#ifndef CHOICE_NO_MAIN
int main(int argc,char**argv){
    assert(argc==2);
    std::ifstream src(argv[1],std::ios::binary);In g[4],b;
    for(u j=0;j<431;j++)for(u k=0;k<3;k++){
        u i,m;read(src,i);read(src,m);assert(j==i&&k==m);
        vec(src,b.a);vec(src,b.e);g[m].append(b);g[3].append(b);
    }
    assert(src.peek()==-1);
    std::cout<<"mode\tkind\tslots\tchoice\theight\tclasses\tchanges\n";
    for(u i=0;i<4;i++)g[i].solve(i);
}
#endif
