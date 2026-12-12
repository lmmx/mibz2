#include "clause.hpp"
struct Screen:Clause{
    using Row=V<u>;
    std::set<Row> previous;
    u seed=33757;
    u rnd(){seed^=seed<<13;seed^=seed>>17;seed^=seed<<5;return seed;}
    void ask(V<double>&price,u strength,u maxout){
        V<double> z=price;
        for(auto&v:z)v+=strength*(1.0+(rnd()%1000)/50.)*1e-10;
        for(auto&v:z)assert(v>=0);
        auto p=walk(z,false,limit-1),q=walk(z,true,limit-1);
        V<std::pair<double,Witness>> newrows;
        double lowest=1e5;
        for(u h=1;h<limit;h++){
            auto&l=p[h];auto&r=q[limit-h];auto s=pick(l),t=pick(r);
            for(u c=0;c<cells.size();c++){
                auto data=cells[c];
                u a=s[c].id,b=t[c].id;
                auto val=s[c].cost+t[c].cost+z[c];
                for(u i=data.low;i<data.high;i++)
                    if(double k=l[i].cost+r[i].cost;k<=val){val=k;a=b=i;}
                lowest=std::min(lowest,val);
                if(val>1.-1e-7)continue;
                Witness w;
                for(u j=h;j;j--){
                    auto x=p[j][a];w.walk.push_back(x.edge);a=x.prior;
                }
                std::reverse(w.walk.begin(),w.walk.end());
                for(u j=limit-h;j;j--){
                    auto x=q[j][b];w.walk.push_back(x.edge);b=x.prior;
                }
                describe(w);
                double have=0;for(u v:w.clause)have+=z[v];
                assert(std::abs(have-val)<1e-5);
                if(!previous.contains(w.clause))newrows.emplace_back(val,std::move(w));
            }
        }
        std::sort(newrows.begin(),newrows.end(),[](auto&x,auto&y){return x.first<y.first;});
        V<Witness> out;
        for(auto&[val,w]:newrows){
            if(out.size()>=maxout)break;
            if(previous.insert(w.clause).second)out.push_back(std::move(w));
        }
        std::cout<<out.size()<<' '<<lowest<<'\n';
        for(auto&w:out){
            for(u c:w.clause)std::cout<<c<<' ';
            std::cout<<-1;
            for(u j:w.walk)std::cout<<' '<<edges[j].original;
            std::cout<<'\n';
        }
        std::cout.flush();
    }
};
int main(int argc,char**argv){
    assert(argc==4);
    std::ios::sync_with_stdio(false);
    std::cin.tie(nullptr);
    Screen g;g.init(argv[1],std::stoul(argv[2]),std::stoul(argv[3]));
    std::cout<<g.cells.size()<<' '<<g.k<<'\n';
    for(auto c:g.cells)std::cout<<c.w<<' '<<c.n<<' '<<c.original<<'\n';
    std::cout.flush();
    for(;;){
        int t;std::cin>>t;
        if(!std::cin||t<0)break;
        u size;std::cin>>size;V<double> cost(g.cells.size());
        for(u i=0;i<size;i++){
            u c;double v;std::cin>>c>>v;
            assert(std::cin&&c<cost.size()&&v>=0);cost[c]=v;
        }
        if(t>0){
            u maximum;std::cin>>maximum;g.ask(cost,t-1,maximum);
        }else{
            V<Byte> f;
            for(auto x:cost)f.push_back(x>.5);
            auto v=g.settle(f);
            std::cout<<v.height<<' '<<v.orders<<' '<<v.extra<<' '<<v.uses<<' '<<v.largest<<std::endl;
        }
    }
}
