#include <chrono>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <initializer_list>
#include <limits>
#include <ratio>
#include <type_traits>

namespace NotexElapsedFixture {
template<typename Ratio> struct Clock {
    using rep = long long;
    using period = Ratio;
    using duration = std::chrono::duration<rep,period>;
    using time_point = std::chrono::time_point<Clock>;
    static constexpr bool is_steady = true;
    static inline rep nowTicks = 0;
    static inline unsigned calls = 0;
    static time_point now() noexcept { ++calls; return time_point(duration(nowTicks)); }
};
}
namespace std::notex_elapsed_chrono {
using std::chrono::duration;
using std::chrono::duration_cast;
using steady_clock = NotexElapsedFixture::Clock<std::nano>;
}
#define chrono notex_elapsed_chrono
#define Scintilla NotexElapsedOriginal
#include "../../scintilla/src/ElapsedPeriod.h"
#undef Scintilla
#undef ELAPSEDPERIOD_H
#define Scintilla NotexElapsedPort
#include "ElapsedPeriod.h"
#undef Scintilla
#undef chrono

namespace NotexElapsedFixture {
template<class Ratio> bool CheckRatio(long long ticks,bool reset) {
    const auto expected=std::chrono::duration_cast<std::chrono::duration<double>>(std::chrono::duration<long long,Ratio>(ticks)).count();
    const auto result=notex_elapsed_period_duration(ticks,Ratio::num,Ratio::den,reset);
    return std::memcmp(&expected,&result.seconds,sizeof(double))==0 && result.reset==reset;
}
extern "C" bool notex_compare_elapsed_period_reference() {
    using C=std::notex_elapsed_chrono::steady_clock;
    size_t cases=0;
    uint64_t random=19;
    for(int sequence=0;sequence<128;++sequence) {
        C::nowTicks=sequence*1000000LL;
        C::calls=0;
        NotexElapsedOriginal::Internal::ElapsedPeriod original;
        NotexElapsedPort::Internal::ElapsedPeriod port;
        if(C::calls!=2)return false;
        for(int i=0;i<4096;++i) {
            random=random*6364136223846793005ULL+1442695040888963407ULL;
            C::nowTicks+=static_cast<long long>((random>>32)&0xfffffff);
            const bool reset=(random&7)==0;
            const auto calls=C::calls;
            const double a=original.Duration(reset),b=port.Duration(reset);
            if(std::memcmp(&a,&b,sizeof(a))!=0||C::calls!=calls+2)return false;
            if(!CheckRatio<std::nano>(C::nowTicks,reset)||!CheckRatio<std::ratio<1>>(C::nowTicks,reset)||!CheckRatio<std::ratio<7>>(C::nowTicks,reset)||!CheckRatio<std::ratio<7,13>>(C::nowTicks,reset))return false;
            ++cases;
        }
    }
    for(const long long ticks:{std::numeric_limits<long long>::min(),-9007199254740993LL,-1LL,0LL,1LL,9007199254740993LL,std::numeric_limits<long long>::max()})for(bool reset:{false,true}){
        if(!CheckRatio<std::nano>(ticks,reset)||!CheckRatio<std::ratio<1>>(ticks,reset)||!CheckRatio<std::ratio<7>>(ticks,reset)||!CheckRatio<std::ratio<7,13>>(ticks,reset))return false;
        ++cases;
    }
    static_assert(sizeof(NotexElapsedOriginal::Internal::ElapsedPeriod)==sizeof(NotexElapsedPort::Internal::ElapsedPeriod));
    static_assert(alignof(NotexElapsedOriginal::Internal::ElapsedPeriod)==alignof(NotexElapsedPort::Internal::ElapsedPeriod));
    std::printf("ElapsedPeriod original clock/reset/ratio differential passed: %zu cases\n",cases);
    return true;
}
}
