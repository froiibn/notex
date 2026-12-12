// The original EditView.cxx for the edit view oracle, unchanged.
//
// Its layout threads are started by RunThreads.h with std::async. In an executable that
// rustc links with MinGW, libstdc++'s std::call_once, which std::future needs, calls a
// null function, so for that toolchain the same function is run on std::thread here.
//
// Scintilla is Copyright 1998-2024 by Neil Hodgson <neilh@scintilla.org>; its
// License.txt describes the conditions under which it may be distributed.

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

#include "scintilla/src/EditView.cxx"
