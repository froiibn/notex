#ifndef NOTEX_SCINTILLA_POSITION_CACHE_FFI_H
#define NOTEX_SCINTILLA_POSITION_CACHE_FFI_H

#include <cstddef>

struct NotexPositionCache;

struct PositionCacheRequest {
	const char *text;
	size_t length;
	double *positions;
	unsigned int style;
	bool unicode;
	bool monospace;
	double monospaceWidth;
};

struct PositionCacheOperations {
	size_t (*hash)(const char *, size_t, unsigned int, bool) noexcept;
	bool (*measure)(void *, const PositionCacheRequest *) noexcept;
};

extern "C" {
NotexPositionCache *notex_position_cache_create(size_t size) noexcept;
void notex_position_cache_destroy(NotexPositionCache *cache) noexcept;
void notex_position_cache_clear(NotexPositionCache *cache) noexcept;
int notex_position_cache_resize(NotexPositionCache *cache, size_t size) noexcept;
size_t notex_position_cache_size(const NotexPositionCache *cache) noexcept;
void notex_position_cache_measure(NotexPositionCache *cache, const PositionCacheRequest *request,
	void *context, const PositionCacheOperations *ops) noexcept;
}

#endif
