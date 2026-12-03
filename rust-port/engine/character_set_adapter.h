// Included inside Lexilla by the generated CharacterSet.h. Keep native inline
// storage and copy semantics; bit operations live in lexer_character_set.rs.
extern "C" {
bool notex_character_set_init(unsigned char *, size_t, int, int, const char *) noexcept;
bool notex_character_set_add(unsigned char *, size_t, int, int) noexcept;
bool notex_character_set_add_string(unsigned char *, size_t, int, const char *) noexcept;
bool notex_character_set_contains(const unsigned char *, size_t, int, int, bool) noexcept;
}

template<int N>
class CharacterSetArray {
	static constexpr int bitsPerChar = 8;
	static constexpr int mask3Bits = 7;
	unsigned char bset[((N-1)/bitsPerChar) + 1] = {};
	bool valueAfter = false;
public:
	enum setBase {
		setNone=0,
		setLower=1,
		setUpper=2,
		setDigits=4,
		setAlpha=setLower|setUpper,
		setAlphaNum=setAlpha|setDigits
	};
	explicit CharacterSetArray(setBase base=setNone, const char *initialSet="", bool valueAfter_=false) noexcept {
		valueAfter = valueAfter_;
		[[maybe_unused]] const bool valid = notex_character_set_init(bset, sizeof(bset), N, base, initialSet);
		assert(valid);
	}
	explicit CharacterSetArray(const char *initialSet, bool valueAfter_=false) noexcept :
		CharacterSetArray(setNone, initialSet, valueAfter_) {
	}
	CharacterSetArray(setBase base, const char *initialSet, [[maybe_unused]] int size_, bool valueAfter_=false) noexcept :
		CharacterSetArray(base, initialSet, valueAfter_) {
		assert(size_ == N);
	}
	void Add(int val) noexcept {
		assert(val >= 0);
		assert(val < N);
		notex_character_set_add(bset, sizeof(bset), N, val);
	}
	void AddString(const char *setToAdd) noexcept {
		[[maybe_unused]] const bool valid = notex_character_set_add_string(bset, sizeof(bset), N, setToAdd);
		assert(valid);
	}
	[[nodiscard]] bool Contains(int val) const noexcept {
		assert(val >= 0);
		return notex_character_set_contains(bset, sizeof(bset), N, val, valueAfter);
	}
	[[nodiscard]] bool Contains(char ch) const noexcept {
		return Contains(static_cast<unsigned char>(ch));
	}
};
