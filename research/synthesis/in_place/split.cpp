#include "driver.hpp"
// Split front by measuring times inside a charged execution. Stage 0
// pays table generation before decoding. Side effect of moving earlier
// is a change in cache order. New writes counted at destination.
using Now=std::chrono::steady_clock;
template<class T> double ms(T dur){return std::chrono::duration<double,std::milli>(dur).count();}
template<int W,bool A>struct Stage{
    std::conditional_t<A,Select<W>,Table<W,3,WHOLE>> tab[6];Bytes temp=Bytes(910000);Totals f;
    __attribute__((noinline)) void run(Inputs&e,int k){
        U hash=1;long n=0;
        double b=0,s=0,m=0;
        for(auto& x:e.x){
            auto t0=Now::now();
            bool made[6]{};
            for(auto id:x.which)if(!made[id]){
                made[id]=true;
                if constexpr(A)tab[id].template make<false>(x.trees[id],f);
                else tab[id].template build<false>(x.trees[id],f);
            }
            auto t1=Now::now();
            D* z=e.out.data();
            unsigned pos=x.pos.front();
            B* p=temp.data();Writing w;
            if constexpr(A)w.init(x.alpha,z);
            bool done=false;
            for(int i=0,j;i<int(x.which.size());i=j){
                int id=x.which[i];
                j=i+1;while(j<int(x.which.size())&&x.which[j]==id)j++;
                if constexpr(A)done=tab[id].template scan<false>(x.b.data(),pos,w,50*(j-i),f);
                else done=tab[id].template scan<false>(x.b.data(),p,pos,temp.data()+50*j,f);
                if(done)break;
            }
            if(!done)throw Incomplete{};
            auto t2=Now::now();
            D* first=z;D*last;
            if constexpr(A)std::tie(first,last)=w.finish(z);
            else last=convert(temp.data(),p-temp.data(),z,x.alpha);
            asm volatile("" : : "r"(first) : "memory");
            auto t3=Now::now();
            b+=ms(t1-t0);s+=ms(t2-t1);m+=ms(t3-t2);
            hash=hash*34267531+(last-first)+first[(last-first)/2]+pos;
            n+=last-first;
        }
        cout<<(A?"apply":"base")<<W<<","<<k<<","<<b<<","<<s<<","<<m<<","<<b+s+m<<","<<n<<","<<hash<<"\n";
    }
};
int main(int argc,char**argv){
    if(argc!=3)return 1;
    Inputs e(argv[1]);int K=atoi(argv[2]);auto t=Now::now();
    for(int k=0;k<100;k++){
        Maps m;asm volatile("" : : "r"(&m) : "memory");
    }
    cout<<"book,"<<ms(Now::now()-t)/100<<","<<sizeof(Maps)<<"\n";
    Stage<10,true> a;Stage<9,true>b;Stage<10,false>c;Stage<9,false>d;
    std::mt19937 gen(1378);
    for(int k=0;k<K;k++){
        std::array<int,4> f{0,1,2,3};
        std::shuffle(f.begin(),f.end(),gen);
        for(auto i:f){if(i==0)a.run(e,k);if(i==1)b.run(e,k);if(i==2)c.run(e,k);if(i==3)d.run(e,k);}
    }
}
