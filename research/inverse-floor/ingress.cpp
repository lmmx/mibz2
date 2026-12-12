#include "ingress.hpp"
using namespace ingress;
struct Reader{
    Bytes wire,covered;
    V<u> base,indices;
    u count=0,pool=0,seen=0;
    void put(u x,u n){
        for(;n;n--){wire.push_back(b(x));x>>=8;}assert(x==0);
    }
    u get(u at,u n)const{
        assert(at+n<=wire.size());u x=0;
        for(;n;n--)x=(x<<8)|wire[at+n-1];
        return x;
    }
    u make(const Block&z,const Boundary&s,const V<Cell>&cells,u end,u side){
        // Descriptor and seed pool. Recover **in reverse order**, independently.
        // side 0=early, 1=late, 2=all. A real table index for each descriptor.
        wire.clear();indices.clear();
        for(u i=0;i<end;i++)if(side==2||u(!cells[i].choose)==side)indices.push_back(i);
        put(indices.size(),2);for(u i=0;i<z.used.n;i++)put(s.hist[z.used.s[i]],4);
        count=0;
        for(u i:indices){
            const auto&c=cells[i];
            put(c.lo,2);put(c.end-c.lo,2);put(c.bit-z.beg,4);put(c.row,4);
            put(c.power,1);put(count,4);
            count+=c.seed.size();
        }
        pool=wire.size();wire.resize(pool+(20*count+7)/8,0);
        Writer w{wire,pool*8};
        for(u i:indices)for(u v:cells[i].seed)w.put(20,v);
        assert(w.pos==pool*8+20*count);return indices.size();
    }
    void replay(const Block&z,const Bytes&data,const Lap&l){
        // No call to Cell. Read only the supplied bytes, original
        // headers and actual entropy payload. Truth and Lap for assertions.
        u n=get(0,2),records=2+4*z.used.n;
        base.clear();u end=0;
        for(u i=0;i<z.used.n;i++)base.push_back(end+=get(2+4*i,4));
        assert(end==z.n);assert(covered.size()==end);seen=0;
        for(u id=n;id;id--){
            u at=records+17*(id-1),g=get(at,2),num=get(at+2,2);
            u x=get(at+8,4),p=get(at+12,1),stop=g+num;
            Cursor c{data,z.beg+get(at+4,4)};
            Cursor w{wire,8*(records+17*n)+20*get(at+13,4)};
            Front list;
            std::array<u,256> now;
            for(u j=g*50;j<stop*50;j++){
                u v=z.book(j).get(c);
                assert(v==z.symbol.at(j)&&c.pos==z.bits.at(j+1));
                if(v==z.used.n+1)break;
                u r=v<2?0:v-1;
                b a;
                if(r>=list.n){
                    u y=w.read(20);
                    auto it=std::upper_bound(base.begin(),base.end(),y);assert(it!=base.end());
                    a=z.used.s[it-base.begin()];now[a]=y;
                    assert(list.n<z.used.n);
                    std::memmove(list.s.data()+1,list.s.data(),list.n);
                    list.s[0]=a;++list.n;++seen;
                }else a=list.pop(r);
                u k=v<2?(1+v)<<p:1;
                p=v<2?p+1:0;
                assert(x+k<=end&&now[a]+k<=end);
                for(u i=0;i<k;i++){
                    assert(z.l[x+i]==a&&l.psi[now[a]+i]==x+i&&!covered[x+i]);
                    covered[x+i]=1;
                }
                x+=k;now[a]+=k;
            }
            assert(w.pos==8*(records+17*n)+20*(id==n?count:get(at+30,4)));
        }
        assert(seen==count);
    }
};
struct Study{
    Partition plan;V<Cell> cells;Reader reader;
    Price cost[Partition::Num][3]{};
    void add(Partition::Method how,const Block&z,const Bytes&data,const Lap&l){
        plan.make(z,how);
        bool done=false;Cursor cursor{data,z.beg};
        Boundary bind(z.used);
        u count=0;
        // No entrance grant to this constructor. The bit feed is serial.
        // Formal state resets at each selected/unselected boundary.
        for(u i=0;i<z.which.size()&&!done;){
            u stop=plan.stop(i,how);
            if(count>=cells.size())cells.emplace_back();
            Cell&c=cells[count++];c.enter(i,stop,cursor.pos,plan.early[i]);
            for(u j=i*50;j<stop*50;j++){
                u v=z.book(j).get(cursor);
                if(v==z.used.n+1){done=true;break;}
                c.action(v);
            }
            bind.apply(c);
            cost[how][!c.choose].add(c,z,cursor.pos);cost[how][2].add(c,z,cursor.pos);
            i=stop;
        }
        assert(done&&cursor.pos==z.end&&bind.x==z.n);
        bind.finish(cells,count);
        reader.covered.assign(z.n,0);
        for(u side=0;side<3;side++){
            u k=reader.make(z,bind,cells,count,side);
            if(!k)continue;
            cost[how][side].wire(2+4*z.used.n,k,reader.count,reader.wire.size());
            if(side==2){
                assert(std::count(reader.covered.begin(),reader.covered.end(),1)==z.n);continue;
            }
            reader.replay(z,data,l);
        }
    }
    void run(const Block&z,const Lap&l,const Bytes&data){
        for(u i=0;i<Partition::Num;i++)add(Partition::Method(i),z,data,l);
    }
    void emit(){
        std::cout<<"rule\tpart\tregions\tseeds\tleading\tcontinued\tpositive_power\tdigits\tmoves\trows\tbits\tbytes\thistogram\tdistance\tdigits_only\tempty\tall_slots\textract_motion\ttail_motion\tseed_bits\tno_ptr\twith_ptr\tmax_touch\n";
        for(u i=0;i<Partition::Num;i++)for(u j=0;j<3;j++){
            auto&q=cost[i][j];if(!q.parts)continue;
            assert(q.footprint==q.pad+q.nomtf);
            q.print(Partition::names[i],j==0?"early":j==1?"late":"all");
        }
    }
};
int main(int argc,char**argv){
    assert(argc==2);Study study;
    each(argv[1],[&](u,const Block&z,const Lap&l,const Bytes&data){study.run(z,l,data);});
    study.emit();
}
