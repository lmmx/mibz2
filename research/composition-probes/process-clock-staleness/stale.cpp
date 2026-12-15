// Three boundary treatments of the process CPU clock on four spinning threads.
// See PLAN.md. Output: arm,round,lead_ns,wall,process,excess,thread_sum,thread_spans
#include <array>
#include <cstdint>
#include <cstdlib>
#include <ctime>
#include <iostream>
#include <omp.h>
#include <sched.h>
using Tick = std::int64_t;
static Tick sample(clockid_t c) {
    timespec t{};
    if (clock_gettime(c, &t)) std::abort();
    return Tick(t.tv_sec) * 1000000000 + t.tv_nsec;
}
static void spin_until(Tick until) {
    while (sample(CLOCK_MONOTONIC_RAW) < until) {}
}
int main() {
    std::array<Tick, 4> own{}, span{};
    std::array<int, 4> cpu{};
    Tick p0 = 0, w0 = 0;
    std::cout << "arm,round,lead_ns,wall,process,excess,thread_sum,thread_spans\n";
#pragma omp parallel num_threads(4)
    {
        int j = omp_get_thread_num();
        cpu_set_t m;
        if (omp_get_num_threads() != 4 || sched_getaffinity(0, sizeof(m), &m) || CPU_COUNT(&m) != 1)
            std::abort();
        cpu[j] = sched_getcpu();
#pragma omp barrier
        for (int i = 0; i < j; i++)
            if (cpu[i] == cpu[j]) std::abort();
        for (int r = 0; r < 48; r++) {
            for (char arm : {'A', 'B', 'C'}) {
                Tick lead = 1000000 + (r % 7) * 543211;
                spin_until(sample(CLOCK_MONOTONIC_RAW) + lead);
                if (arm == 'B') (void)sample(CLOCK_THREAD_CPUTIME_ID);  // refresh own runtime
#pragma omp barrier
                if (!j) {
                    p0 = sample(CLOCK_PROCESS_CPUTIME_ID);
                    w0 = sample(CLOCK_MONOTONIC_RAW);
                }
#pragma omp barrier
                Tick a = sample(CLOCK_MONOTONIC_RAW);
                Tick b = arm == 'C' ? 0 : sample(CLOCK_THREAD_CPUTIME_ID);
                spin_until(w0 + 19000000);
                own[j] = arm == 'C' ? 0 : sample(CLOCK_THREAD_CPUTIME_ID) - b;  // A, B: refresh before close
                span[j] = sample(CLOCK_MONOTONIC_RAW) - a;
#pragma omp barrier
                if (!j) {
                    Tick w1 = sample(CLOCK_MONOTONIC_RAW);
                    Tick p1 = sample(CLOCK_PROCESS_CPUTIME_ID);
                    Tick wall = w1 - w0, cost = p1 - p0, c = 0, s = 0;
                    for (int i = 0; i < 4; i++) {
                        c += own[i];
                        s += span[i];
                    }
                    std::cout << arm << ',' << r << ',' << lead << ',' << wall << ',' << cost << ','
                              << cost - 4 * wall << ',' << c << ',' << s << '\n';
                }
#pragma omp barrier
            }
        }
    }
}
