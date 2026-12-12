#include <set>
#include "../couples/geometry.hpp"
#include <random>
using namespace adjacent;
struct Point{int x,y;};
struct Node{
    int mass,n1;
    Node operator+(Node z)const{return {mass+z.mass,n1+z.n1};}
    int range()const{return std::min(n1,mass-n1);}
};
struct Meter{
    long visits=0,changes=0,active=0,binary=0,tiny=0,bits=0,pairs=0,branches=0;
    void observe(Node left,Node right){
        auto all=left+right;
        int z=std::min({left.mass,right.mass,all.range()});
        if(z==0)return;
        active++;binary+=(z==1);tiny+=(z<4);bits+=32-__builtin_clz(z);
        pairs+=(all.mass==2);
    }
    // Internal cells of X for one node of Y. The split levels are the
    // most significant different bits of consecutive X positions.
    void analyse(Point*p,int n,int k){
        visits+=n;
        int mask=1<<k;
        int b=(p->y&mask)!=0;
        Node value{1,b};
        Node pending[32];
        int level[32];int top=0;
        for(int i=1;i<n;i++){
            int d=32-__builtin_clz(p[i-1].x^p[i].x);
            int r=(p[i].y&mask)!=0;
            changes+=(b!=r);b=r;
            while(top&&level[top-1]<d){
                auto left=pending[--top];
                observe(left,value);value=value+left;
            }
            assert(top<32&&(!top||level[top-1]>d));
            pending[top]=value;level[top++]=d;
            value={1,r};
        }
        while(top){
            auto left=pending[--top];
            observe(left,value);value=value+left;
        }
        assert(value.mass==n&&value.range()>0);
    }
    // Fixed dyadic Y with empty sides omitted. The scalar observation
    // at each split uses only margins for its range computation.
    void visit(Point*p,Point*q,int n){
        if(n<2)return;
        int same=p->y,diff=0;
        for(int i=1;i<n;i++)diff|=p[i].y^same;
        if(!diff)return;
        int k=31-__builtin_clz(diff);
        analyse(p,n,k);branches++;
        int mask=1<<k;
        int z=0;
        for(int i=0;i<n;i++)z+=!(p[i].y&mask);
        int a=0,b=z;
        for(int i=0;i<n;i++){
            int &t=(p[i].y&mask)?b:a;
            q[t++]=p[i];
        }
        assert(a==z&&b==n);
        visit(q,p,z);visit(q+z,p+z,n-z);
    }
    void test(Point*p,int n){
        // Independent verification by enumerating pairs. Mixed
        // intersections are precisely the possible pairs of LCA levels.
        std::set<std::array<int,4>> keys;
        for(int i=0;i<n;i++)for(int j=0;j<i;j++){
            if(p[i].y==p[j].y)continue;
            int a=32-__builtin_clz(p[i].x^p[j].x);
            int b=32-__builtin_clz(p[i].y^p[j].y);
            keys.insert({a,p[i].x>>a,b,p[i].y>>b});
        }
        int w=0,l=0,t=0,r=0;
        for(auto [a,x,b,y]:keys){
            int c[2][2]={};
            for(int i=0;i<n;i++)if((p[i].x>>a)==x&&(p[i].y>>b)==y)
                ++c[p[i].x>>(a-1)&1][p[i].y>>(b-1)&1];
            int f=c[0][0],g=c[1][0],h=c[0][1],j=c[1][1];
            int m=std::min({f+g,h+j,f+h,g+j});assert(m>0);
            w+=32-__builtin_clz(m);l+=m==1;t+=m<4;r+=f+g+h+j==2;
        }
        vector<Point> q(n);
        visit(p,q.data(),n);
        assert((long)keys.size()==active&&w==bits&&l==binary&&t==tiny&&r==pairs&&changes<=active);
    }
};
struct Record{
    std::array<int,256> base{},frequency{},rank{};
    int xpow(int width)const{return 32-__builtin_clz(std::max(width-1,1));}
    vector<int> x;
    int runs=0;
    Record(const Bytes&v){
        for(auto c:v)frequency[c]++;
        int k=0,r=0;
        for(int c=0;c<256;c++){
            base[c]=k;k+=frequency[c];
            if(frequency[c])rank[c]=r++;
        }
        int start=0,w=0;
        for(int i=0;i<k;i++){
            if(!i||v[i-1]!=v[i]){start=i;runs++;}
            w=std::max(w,i+1-start);
        }
        int b=xpow(w);
        assert(((long)runs<<b)<(1LL<<31));
        r=0;
        for(int i=0;i<k;i++){
            if(!i||v[i-1]!=v[i]){start=i;r++;}
            x.push_back(((r-1)<<b)+i-start);
        }
    }
};
int main(int argc,char**argv){
    if(argc<3){
        std::mt19937 gen(78112);int checks=0;
        for(int n=2;n<=64;n++)for(int k=0;k<80;k++){
            int m=1+gen()%n,x=0;vector<Point> p;
            for(int j=0;j<n;j++){x+=1+gen()%17;p.push_back({x,int(gen()%m)});}
            Meter u;u.test(p.data(),n);checks++;
        }
        std::cout<<"exhaustive pair comparisons "<<checks<<"\n";return 0;
    }
    std::cout<<"block,n,m,runs,X,Y,symbols,arrivals,changes,active,binary,tiny,pairs,bits\n";
    for(int i=0;i<(argc>3?atoi(argv[3]):431);i++){
        auto hash=key(argv[1],i);
        if(!std::filesystem::exists(argv[2]+std::string("/")+std::to_string(hash)+".bands"))continue;
        Data d=Data::load(argv[2],hash);
        auto&v=d.letters;int m=d.m;
        Record r(v);vector<Point> a(m),b(m);
        for(int xi:{0,1})for(int yi:{0,1,2,3}){
            auto h=r.base;
            for(int j=0;j<m;j++){
                int c=v[j],s=h[c]++;
                int y=yi==0?c:yi==1?r.rank[c]:yi==2?s:r.base[c]+r.frequency[c]/2;
                a[j]={xi?r.x[j]:j,y};
            }
            Meter z;z.visit(a.data(),b.data(),m);
            assert(z.active>=z.changes);
            std::cout<<i<<","<<d.n<<","<<m<<","<<r.runs<<","<<xi<<","<<yi<<","<<z.branches+1<<","<<z.visits<<","<<z.changes<<","<<z.active<<","<<z.binary<<","<<z.tiny<<","<<z.pairs<<","<<z.bits<<"\n";
        }
    }
}
