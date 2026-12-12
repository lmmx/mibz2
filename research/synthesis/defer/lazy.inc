    static constexpr u nil=inf;
    static constexpr wide mask=(1u<<21)-1;
    static constexpr bool linked=Mode==1,stream=Mode==2;
    u at=0,ready=0,head=nil,tail=nil;
    V<u> events;
    u pending=0,high=0,depth=0,words=0,reads=0,flushes=0,triggers=0,terms=0,peak=0;
    static wide fields(const Stripe&v){return (wide(v.donor)<<32)|v.cut;}
    static void assign(Stripe&v,wide data){v.donor=u(data>>32);v.cut=u(data);}
    void reset(){
        at=ready=0;head=tail=nil;events.clear();
        pending=high=depth=words=reads=flushes=triggers=terms=peak=0;
    }
    void read(u until){
        assert(at<=until&&until<=h);
        if constexpr(Count)if(until>at){reads++;peak=std::max(peak,until-at);}
        u first=late.seed.size()-(h-at);
        assert(first>=8);
        while(until>at){
            auto n=std::min(until-at,8u);
            wide v;
            std::memcpy(&v,late.seed.data()+first+n-8,8);
            v>>=(8-n)*8;
            s.z[0]=plus(s.z[0],badge::place(v,at));
            if constexpr(Count)words++;
            first+=n;
            at+=n;
        }
    }
    void apply(u event){
        auto&v=env.p[event>>1];
        auto start=linked?u(fields(v)>>42):v.donor;
        read(start+((event&1)?v.length:0));
        if(event&1){
            assert(!frames.empty()&&v.length>8);
            close(v,start,frames.back().v);
            frames.pop_back();
        }else{
            frames.push_back({s.z[0]});
            if constexpr(Count)depth=std::max(depth,u(frames.size()));
        }
    }
    void append(u event){
        if constexpr(stream)apply(event);
        else{
            if constexpr(linked){
                assert(event<=mask);
                if(head==nil)head=event;
                else{
                    auto&v=env.p[tail>>1];
                    u shift=(tail&1)?21:0;
                    assert(((fields(v)>>shift)&mask)==0);
                    assign(v,fields(v)|(wide(event)<<shift));
                }
                tail=event;
            }else events.push_back(event);
            if constexpr(Count)high=std::max(high,++pending);
        }
    }
    void promote(){
        auto&stack=env.open;
        while(ready<stack.size()){
            auto a=stack[ready++];
            auto&v=env.p[a.id];
            assert(v.mass==inf&&a.top<(1u<<20));
            if constexpr(linked)assign(v,wide(a.top)<<42);
            else v.donor=a.top;
            append(2*a.id);
        }
    }
    void flush(){
        if constexpr(Count){flushes++;pending=0;}
        if constexpr(linked){
            while(head!=nil){
                u x=head;
                head=x==tail?nil:u((fields(env.p[x>>1])>>((x&1)?21:0))&mask);
                apply(x);
            }
            tail=nil;
        }else if constexpr(!stream){
            for(auto x:events)apply(x);
            events.clear();
        }
        read(h);
        assert(frames.size()==ready);
    }
    void issue(const Stripe&v){
        assert(h+v.times<=late.size&&env.c.paid<env.n);
        env.c.fresh++;env.c.lit+=v.times;env.c.paid++;
        late.add(v.a,v.times);h+=v.times;
    }
    void done(u x,u len,u mass,u dest){
        auto&v=env.p[x];
        assert(v.mass==inf&&mass);
        if(len<=8){
            assert(ready<env.open.size());
            assign(v,late.recent(len));recovered++;
            v.length=len;v.mass=mass;v.to=dest;
        }else{
            promote();
            v.length=len;v.mass=mass;v.to=dest;
            append(2*x+1);
            ready--;
        }
    }
    void request(const Stripe&v){
        assert(v.mass>0&&v.mass!=inf);
        if(v.length>8){
            if constexpr(Count)triggers++;
            promote();flush();
            // The last flush may have acquired this very instruction.
            s.z[0]=plus(s.z[0],badge::place(fields(v),h));
            issued++;at+=v.length;
        }
        late.request(fields(v),v.length);
        h+=v.length;
    }
