// Scintilla's RunThreads.h starts its threads with std::async. In an executable that
// rustc links with MinGW, libstdc++'s std::call_once, which std::future needs, calls a
// null function, so for that toolchain the same function is run on std::thread here.
// Included before the originals that use it.
#ifdef __MINGW32__
#define RUNTHREADS_H

#include <cstddef>
#include <thread>
#include <vector>

namespace Scintilla::Internal {

template<typename Func>
void RunThreads(size_t threads, Func fun) {
	if (threads <= 1) {
		fun();
		return;
	}
	std::vector<std::thread> running;
	for (size_t th = 0; th < threads; th++)
		running.emplace_back(fun);
	for (std::thread &thread : running)
		thread.join();
}

}
#endif
