#include <memory>
#include <cstring>
#include "EncodingMapper.h"
#include "uchardet.h"

extern "C" int notex_original_detect_code_page(const char *bytes, size_t length) noexcept {
	try {
		const std::unique_ptr<void, decltype(&uchardet_delete)> detector(uchardet_new(), uchardet_delete);
		if (!detector || uchardet_handle_data(detector.get(), bytes, length) != 0)
			return -1;
		uchardet_data_end(detector.get());
		const char *name = uchardet_get_charset(detector.get());
		return name && _stricmp(name, "TIS-620") != 0 ?
			EncodingMapper::getInstance().getEncodingFromString(name) : -1;
	} catch (...) {
		return -1;
	}
}
