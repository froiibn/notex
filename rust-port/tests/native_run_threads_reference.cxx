#include <algorithm>
#include <atomic>
#include <chrono>
#include <condition_variable>
#include <cstddef>
#include <cstdio>
#include <cstdlib>
#include <exception>
#include <future>
#include <memory>
#include <mutex>
#include <stdexcept>
#include <string>
#include <thread>
#include <vector>
#ifdef NOTEX_RUN_THREADS_ALLOCATION_TEST
namespace {thread_local int threadAllocationFailure=-1;}
void*operator new(size_t size){if(threadAllocationFailure==0){threadAllocationFailure=-1;throw std::bad_alloc();}if(threadAllocationFailure>0)--threadAllocationFailure;if(void*p=std::malloc(size?size:1))return p;throw std::bad_alloc();}
void operator delete(void*p)noexcept{std::free(p);}void operator delete(void*p,size_t)noexcept{std::free(p);}
void*operator new[](size_t size){return ::operator new(size);}void operator delete[](void*p)noexcept{std::free(p);}void operator delete[](void*p,size_t)noexcept{std::free(p);}
#endif
namespace PortThreads {
#include "../engine/scintilla_run_threads_adapter.inc"
}
namespace OriginalThreads {
#include "notex_reference_run_threads.inc"
}
namespace {
struct Shared {
 std::atomic<int>copies{0},destroyed{0},calls{0},finished{0},active{0},maximum{0};
 std::mutex mutex;std::condition_variable wake;size_t workers=1;
 int throwCopy=-1,throwWorker=-1;std::thread::id parent=std::this_thread::get_id();
 std::atomic<int>childCalls{0};
};
struct Worker {
 std::shared_ptr<Shared>state;int ordinal=0;
 explicit Worker(std::shared_ptr<Shared>s):state(std::move(s)){}
 Worker(const Worker&other):state(other.state),ordinal(++state->copies){if(ordinal==state->throwCopy)throw std::runtime_error("copy failure");}
 Worker(Worker&&other)noexcept:state(std::move(other.state)),ordinal(other.ordinal){}
 ~Worker(){if(state)++state->destroyed;}
 void operator()(){
  ++state->calls;if(std::this_thread::get_id()!=state->parent)++state->childCalls;
  const int now=++state->active;int maximum=state->maximum;while(now>maximum&&!state->maximum.compare_exchange_weak(maximum,now)){}
  // The copy-throw test deliberately launches fewer tasks; do not wait there.
  if(state->throwCopy<0&&state->workers>1){std::unique_lock<std::mutex>lock(state->mutex);state->wake.notify_all();state->wake.wait(lock,[this]{return state->calls>=static_cast<int>(state->workers);});state->wake.notify_all();}
  --state->active;++state->finished;
  if(ordinal==state->throwWorker)throw std::runtime_error("worker "+std::to_string(ordinal));
 }
};
struct Result {int copies,destroyed,calls,finished,maximum,child;std::string failure;bool operator==(const Result&o)const{return copies==o.copies&&destroyed==o.destroyed&&calls==o.calls&&finished==o.finished&&maximum==o.maximum&&child==o.child&&failure==o.failure;}};
template<bool Port>Result Run(size_t threads,int copyFailure,int workerFailure,int allocationFailure=-1){
 auto state=std::make_shared<Shared>();state->workers=threads;state->throwCopy=copyFailure;state->throwWorker=workerFailure;std::string failure;
#ifdef NOTEX_RUN_THREADS_ALLOCATION_TEST
 threadAllocationFailure=allocationFailure;
#else
 (void)allocationFailure;
#endif
 try {Worker worker(state);if constexpr(Port)PortThreads::RunThreads(threads,worker);else OriginalThreads::RunThreads(threads,worker);}catch(const std::runtime_error&e){failure=e.what();}
 catch(const std::bad_alloc&){failure="bad_alloc";}
#ifdef NOTEX_RUN_THREADS_ALLOCATION_TEST
 threadAllocationFailure=-1;
#endif
 // Vector destruction must have joined every launched task even after get/copy failure.
 return{state->copies,state->destroyed,state->calls,state->finished,state->maximum,state->childCalls,failure};
}
bool ControllerFailureOrder(){
 struct State{std::vector<std::pair<unsigned,size_t>>events;int fail=-1;}state;
 const auto call=[](void*opaque,unsigned op,size_t value)noexcept{auto&s=*static_cast<State*>(opaque);s.events.push_back({op,value});return static_cast<int>(s.events.size())!=s.fail;};
 for(size_t threads:{size_t(0),size_t(1),size_t(2),size_t(7)})for(int fail=-1;fail<18;++fail){state.events.clear();state.fail=fail;const bool ok=PortThreads::notex_run_threads(&state,threads,call);std::vector<std::pair<unsigned,size_t>>expected;if(threads<=1)expected.push_back({0,0});else{expected.push_back({1,threads});for(size_t i=0;i<threads;++i)expected.push_back({2,i});for(size_t i=0;i<threads;++i)expected.push_back({3,i});}const bool expectedOk=fail<1||static_cast<size_t>(fail)>expected.size();if(!expectedOk)expected.resize(fail);if(state.events!=expected||ok!=expectedOk)return false;}
 return true;
}
}
extern "C" bool notex_compare_run_threads_reference(){
 if(!ControllerFailureOrder())return false;
 for(size_t threads:{size_t(0),size_t(1),size_t(2),size_t(4),size_t(8)})for(int iteration=0;iteration<5;++iteration)for(int workerFailure:{-1,1,2,3}){
  const auto a=Run<true>(threads,-1,workerFailure),b=Run<false>(threads,-1,workerFailure);
  // Concurrent maximum is scheduling-dependent after the barrier opens. Every
  // worker arriving at the barrier proves actual overlap; at least N-1 can run.
  if(a.copies!=b.copies||a.destroyed!=b.destroyed||a.calls!=b.calls||a.finished!=b.finished||a.child!=b.child||a.failure!=b.failure||a.calls!=a.finished||a.maximum<1||b.maximum<1){std::fprintf(stderr,"thread mismatch %zu/%d\n",threads,workerFailure);return false;}
  if(threads>1&&(a.child!=static_cast<int>(threads)||b.child!=static_cast<int>(threads)||a.maximum<static_cast<int>(threads)-1||b.maximum<static_cast<int>(threads)-1))return false;
 }
 for(size_t threads:{size_t(2),size_t(4),size_t(8)})for(int copyFailure=1;copyFailure<12;++copyFailure){const auto a=Run<true>(threads,copyFailure,-1),b=Run<false>(threads,copyFailure,-1);if(a.copies!=b.copies||a.destroyed!=b.destroyed||a.calls!=b.calls||a.finished!=b.finished||a.child!=b.child||a.failure!=b.failure||a.calls!=a.finished)return false;}
#ifdef NOTEX_RUN_THREADS_ALLOCATION_TEST
 // MSVC's task scheduler has process-terminating allocation paths; inject at
 // vector allocation only there. GNU additionally covers async allocations.
#ifdef _MSC_VER
 constexpr int allocationPoints=1;
#else
 constexpr int allocationPoints=40;
#endif
 for(size_t threads:{size_t(2),size_t(4),size_t(8)})for(int allocation=0;allocation<allocationPoints;++allocation){const auto a=Run<true>(threads,999999,-1,allocation),b=Run<false>(threads,999999,-1,allocation);if(a.copies!=b.copies||a.destroyed!=b.destroyed||a.calls!=b.calls||a.finished!=b.finished||a.child!=b.child||a.failure!=b.failure||a.calls!=a.finished){std::fprintf(stderr,"thread allocation mismatch %zu/%d\n",threads,allocation);return false;}}
#endif
 std::puts("PASS original RunThreads 0/1/2/4/8 workers, actual overlap, functor copies, worker/get/launch failure joining, Rust callback short circuit");return true;
}
