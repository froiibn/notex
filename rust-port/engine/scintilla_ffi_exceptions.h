#ifndef NOTEX_SCINTILLA_FFI_EXCEPTIONS_H
#define NOTEX_SCINTILLA_FFI_EXCEPTIONS_H

#include <exception>

template <typename Result, typename Callback>
Result GuardEngineCallback(std::exception_ptr &failure, Result fallback, Callback callback) noexcept {
	try {
		return callback();
	} catch (...) {
		failure = std::current_exception();
		return fallback;
	}
}

#endif
