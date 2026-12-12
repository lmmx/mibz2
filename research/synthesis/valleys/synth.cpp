#define main audit_main
#include "audit.cpp"
#undef main
int main(){
    L n=0,cp=0,shorter=0,isolated=0,tries=0;
    auto trial=[&](const Data&d){
        Sweep v(d);Aud a(d.bands.size());Program p;v.emit(d,p,a);
        Sum z;auto t=evaluate(d,p,Truth(d),z);n+=d.m;cp+=a.valley;isolated+=a.self;
        shorter+=int(t.size())<d.m;++tries;
    };
    // Exhaust every labelled permutation up to eight positions and
    // all marks. Trivial letter order, arbitrary order of landings.
    for(int m=1;m<=8;m++){
        V dest(m);std::iota(dest.begin(),dest.end(),0);
        do{
            Data d{};d.m=m;d.letters.resize(m,1);
            for(int j=0;j<m;j++){
                d.bands.push_back({j+1,dest[j],j});d.dict.push_back(Bytes{uint8_t(j),1});
            }
            for(int i=0;i<m;i++){d.mark=i;trial(d);}
        }while(std::next_permutation(dest.begin(),dest.end()));
    }
    std::mt19937 rng(5500);
    for(int a=0;a<4500;a++){
        Data d{};int m=d.m=1+rng()%1440;d.mark=rng()%m;
        int alpha=1+rng()%128;V cuts,lens;
        for(int i=0;i<m;){
            int u=std::min<int>(m-i,1+rng()%std::max(1,m/5));
            cuts.push_back(i);lens.push_back(u);i+=u;
            d.dict.push_back(Bytes{uint8_t(rng()),uint8_t(rng()%alpha)});
        }
        std::sort(d.dict.begin(),d.dict.end(),[](auto&u,auto&v){return u.back()<v.back();});
        V p(lens.size());std::iota(p.begin(),p.end(),0);std::shuffle(p.begin(),p.end(),rng);
        int t=0;
        for(int i=0;i<int(p.size());i++){
            int q=p[i];t+=lens[q];d.bands.push_back({t,cuts[q],i});
            d.letters.insert(d.letters.end(),lens[q],d.dict[i].back());
        }
        std::shuffle(d.letters.begin(),d.letters.end(),rng);
        trial(d);
    }
    std::cout<<"cases "<<tries<<" rows "<<n<<" pairs "<<cp<<" fixed "<<isolated<<" short_mark "<<shorter<<'\n';
}
