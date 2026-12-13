// Exercise the two clocks without a decoder, using four singleton masks.
#include <array>
#include <cstdint>
#include <cstdlib>
#include <ctime>
#include <iostream>
#include <omp.h>
#include <sched.h>
using Tick=std::int64_t;
Tick sample(clockid_t c){
    timespec t{};
    if(clock_gettime(c,&t))std::abort();
    return Tick(t.tv_sec)*1000000000+t.tv_nsec;
}
int main(){
    std::array<Tick,4> own{},span{};
    std::array<int,4> cpu{};
    Tick from=0,p=0;
    std::cout<<"window,wall,process,thread_sum,thread_spans\n";
    #pragma omp parallel num_threads(4)
    {
        int j=omp_get_thread_num();
        cpu_set_t m;
        if(omp_get_num_threads()!=4||sched_getaffinity(0,sizeof(m),&m)||CPU_COUNT(&m)!=1)
            std::abort();
        cpu[j]=sched_getcpu();
        #pragma omp barrier
        for(int i=0;i<j;i++)if(cpu[i]==cpu[j])std::abort();
        for(int r=0;r<48;r++){
            // Vary the unmeasured lead without varying how long the probe runs.
            Tick until=sample(CLOCK_MONOTONIC_RAW)+1000000+(r%7)*543211;
            while(sample(CLOCK_MONOTONIC_RAW)<until){}
            #pragma omp barrier
            if(!j){p=sample(CLOCK_PROCESS_CPUTIME_ID);from=sample(CLOCK_MONOTONIC_RAW);}
            #pragma omp barrier
            Tick a=sample(CLOCK_MONOTONIC_RAW);
            Tick b=sample(CLOCK_THREAD_CPUTIME_ID);
            while(sample(CLOCK_MONOTONIC_RAW)-from<19000000){}
            own[j]=sample(CLOCK_THREAD_CPUTIME_ID)-b;
            span[j]=sample(CLOCK_MONOTONIC_RAW)-a;
            #pragma omp barrier
            if(!j){
                Tick wall=sample(CLOCK_MONOTONIC_RAW)-from;
                Tick cost=sample(CLOCK_PROCESS_CPUTIME_ID)-p;
                Tick c=0,s=0;
                for(int i=0;i<4;i++){c+=own[i];s+=span[i];}
                std::cout<<r<<','<<wall<<','<<cost<<','<<c<<','<<s<<'\n';
            }
            #pragma omp barrier
        }
    }
}
