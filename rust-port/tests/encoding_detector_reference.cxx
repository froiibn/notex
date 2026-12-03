// Original vendor code, independently compiled only for differential tests.
#include <cstring>
#include <memory>
#include "uchardet.h"
#include "EncodingMapper.h"
#include "nsMBCSSM.cpp"
#include "nsEscSM.cpp"
#include "LangBulgarianModel.cpp"
#include "LangCyrillicModel.cpp"
#include "LangGreekModel.cpp"
#include "LangHebrewModel.cpp"
#include "LangHungarianModel.cpp"
#include "LangThaiModel.cpp"
#include "JISFreq.tab"
#include "Big5Freq.tab"
#include "EUCKRFreq.tab"
#include "EUCTWFreq.tab"
#include "GB2312Freq.tab"
#include "JpCntx.cpp"
#include "nsLatin1Prober.cpp"
#include "encoding_detector_tables_reference.h"

extern "C" __declspec(dllexport) size_t reference_name(const char *bytes, size_t length, char *output, size_t capacity)
{
	std::unique_ptr<void, decltype(&uchardet_delete)> detector(uchardet_new(), uchardet_delete);
	uchardet_handle_data(detector.get(), bytes, length);
	uchardet_data_end(detector.get());
	const char *name = uchardet_get_charset(detector.get());
	const size_t size = std::strlen(name);
	if (capacity) {
		const size_t count = size < capacity - 1 ? size : capacity - 1;
		std::memcpy(output, name, count); output[count] = 0;
	}
	return size;
}
extern "C" __declspec(dllexport) int reference_code_page(const char *bytes, size_t length)
{
	char name[64]; reference_name(bytes, length, name, sizeof(name));
	return _stricmp(name, "TIS-620") ? EncodingMapper::getInstance().getEncodingFromString(name) : -1;
}
extern "C" __declspec(dllexport) int reference_from_index(int index) {return EncodingMapper::getInstance().getEncodingFromIndex(index);}
extern "C" __declspec(dllexport) int reference_to_index(int page) {return EncodingMapper::getInstance().getIndexFromEncoding(page);}
extern "C" __declspec(dllexport) int reference_from_alias(const char *name, size_t) {return EncodingMapper::getInstance().getEncodingFromString(name);}
