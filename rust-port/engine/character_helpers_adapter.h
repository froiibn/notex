// Runtime policy is Rust. Constant evaluation and generic C++ operator
// contracts remain a native compile-time boundary under the C++17 ABI.
extern "C" {
bool notex_character_predicate(unsigned int, int, int) noexcept;
long long notex_character_case_signed(long long, bool) noexcept;
unsigned long long notex_character_case_unsigned(unsigned long long, bool) noexcept;
struct NotexCharacterPair { unsigned long long left, right; };
bool notex_character_any(const NotexCharacterPair *, size_t) noexcept;
bool notex_character_starts_with(const char *, size_t, char) noexcept;
}

template <typename T>
constexpr auto NotexCharacterNumber(T value) noexcept {
	if constexpr (std::is_enum_v<T>) return static_cast<std::underlying_type_t<T>>(value);
	else return value;
}
template <typename A, typename B>
constexpr NotexCharacterPair NotexCharacterComparison(A left, B right) noexcept {
	using Common = decltype(+NotexCharacterNumber(left) + +NotexCharacterNumber(right));
	return {static_cast<unsigned long long>(static_cast<Common>(NotexCharacterNumber(left))),
		static_cast<unsigned long long>(static_cast<Common>(NotexCharacterNumber(right)))};
}
template <typename T, typename... Args>
constexpr bool AnyOf(T t, Args... args) noexcept {
#if defined(__clang__)
	static_assert(__is_integral(T) || __is_enum(T));
#endif
	if constexpr ((std::is_integral_v<T> || std::is_enum_v<T>) && sizeof(T) <= 8 &&
		(((std::is_integral_v<Args> || std::is_enum_v<Args>) && sizeof(Args) <= 8) && ...)) {
		if (!__builtin_is_constant_evaluated()) {
			const NotexCharacterPair pairs[] = {{0, 0}, NotexCharacterComparison(t, args)...};
			return notex_character_any(pairs + 1, sizeof...(Args));
		}
	}
	return ((t == args) || ...);
}
template <typename T, typename... Args>
constexpr void AnyOf([[maybe_unused]] T *t, [[maybe_unused]] Args... args) noexcept {}
template <typename T, typename... Args>
constexpr void AnyOf([[maybe_unused]] const T *t, [[maybe_unused]] Args... args) noexcept {}

constexpr int charTab = 0x09;
constexpr int charCarriageReturn = 0x0D;
constexpr bool IsASpace(int ch) noexcept {
	if (!__builtin_is_constant_evaluated()) return notex_character_predicate(0, ch, 0);
	return ch == ' ' || (ch >= charTab && ch <= charCarriageReturn);
}
constexpr bool IsASpaceOrTab(int ch) noexcept {
	if (!__builtin_is_constant_evaluated()) return notex_character_predicate(1, ch, 0);
	return ch == ' ' || ch == '\t';
}
constexpr bool IsADigit(int ch) noexcept {
	if (!__builtin_is_constant_evaluated()) return notex_character_predicate(2, ch, 0);
	return ch >= '0' && ch <= '9';
}
constexpr bool IsAHeXDigit(int ch) noexcept {
	if (!__builtin_is_constant_evaluated()) return notex_character_predicate(3, ch, 0);
	return (ch >= '0' && ch <= '9') || (ch >= 'A' && ch <= 'F') || (ch >= 'a' && ch <= 'f');
}
constexpr bool IsAnOctalDigit(int ch) noexcept {
	if (!__builtin_is_constant_evaluated()) return notex_character_predicate(4, ch, 0);
	return ch >= '0' && ch <= '7';
}
constexpr bool IsADigit(int ch, int base) noexcept {
	if (!__builtin_is_constant_evaluated()) return notex_character_predicate(5, ch, base);
	if (base <= 10) return ch >= '0' && ch < '0' + base;
	return (ch >= '0' && ch <= '9') || (ch >= 'A' && ch < 'A' + base - 10) || (ch >= 'a' && ch < 'a' + base - 10);
}
constexpr bool IsASCII(int ch) noexcept {
	if (!__builtin_is_constant_evaluated()) return notex_character_predicate(6, ch, 0);
	return ch >= 0 && ch <= 0x7F;
}
constexpr bool IsLowerCase(int ch) noexcept {
	if (!__builtin_is_constant_evaluated()) return notex_character_predicate(7, ch, 0);
	return ch >= 'a' && ch <= 'z';
}
constexpr bool IsUpperCase(int ch) noexcept {
	if (!__builtin_is_constant_evaluated()) return notex_character_predicate(8, ch, 0);
	return ch >= 'A' && ch <= 'Z';
}
constexpr bool IsUpperOrLowerCase(int ch) noexcept {
	if (!__builtin_is_constant_evaluated()) return notex_character_predicate(9, ch, 0);
	return IsLowerCase(ch) || IsUpperCase(ch);
}
constexpr bool IsAlphaNumeric(int ch) noexcept {
	if (!__builtin_is_constant_evaluated()) return notex_character_predicate(10, ch, 0);
	return IsADigit(ch) || IsLowerCase(ch) || IsUpperCase(ch);
}
constexpr bool isspacechar(int ch) noexcept {
	if (!__builtin_is_constant_evaluated()) return notex_character_predicate(11, ch, 0);
	return ch == ' ' || (ch >= charTab && ch <= charCarriageReturn);
}
constexpr bool iswordchar(int ch) noexcept {
	if (!__builtin_is_constant_evaluated()) return notex_character_predicate(12, ch, 0);
	return IsAlphaNumeric(ch) || ch == '.' || ch == '_';
}
constexpr bool iswordstart(int ch) noexcept {
	if (!__builtin_is_constant_evaluated()) return notex_character_predicate(13, ch, 0);
	return IsAlphaNumeric(ch) || ch == '_';
}
constexpr bool isoperator(int ch) noexcept {
	if (!__builtin_is_constant_evaluated()) return notex_character_predicate(14, ch, 0);
	if (IsAlphaNumeric(ch)) return false;
	return ch == '%' || ch == '^' || ch == '&' || ch == '*' || ch == '(' || ch == ')' || ch == '-' || ch == '+' ||
		ch == '=' || ch == '|' || ch == '{' || ch == '}' || ch == '[' || ch == ']' || ch == ':' || ch == ';' ||
		ch == '<' || ch == '>' || ch == ',' || ch == '/' || ch == '?' || ch == '!' || ch == '.' || ch == '~';
}
constexpr bool IsAGraphic(int ch) noexcept {
	if (!__builtin_is_constant_evaluated()) return notex_character_predicate(15, ch, 0);
	return ch > ' ' && ch <= '~';
}
template <typename T>
constexpr T MakeUpperCase(T ch) noexcept {
	if constexpr (std::is_integral_v<T> && sizeof(T) <= 8) {
		if (!__builtin_is_constant_evaluated()) {
			if constexpr (std::is_signed_v<T>) return static_cast<T>(notex_character_case_signed(ch, true));
			else return static_cast<T>(notex_character_case_unsigned(ch, true));
		}
	}
	if (ch < 'a' || ch > 'z') return ch;
	return ch - 'a' + 'A';
}
template <typename T>
constexpr T MakeLowerCase(T ch) noexcept {
	if constexpr (std::is_integral_v<T> && sizeof(T) <= 8) {
		if (!__builtin_is_constant_evaluated()) {
			if constexpr (std::is_signed_v<T>) return static_cast<T>(notex_character_case_signed(ch, false));
			else return static_cast<T>(notex_character_case_unsigned(ch, false));
		}
	}
	if (ch < 'A' || ch > 'Z') return ch;
	return ch - 'A' + 'a';
}

int CompareCaseInsensitive(const char *a, const char *b) noexcept;
bool EqualCaseInsensitive(std::string_view a, std::string_view b) noexcept;
int CompareNCaseInsensitive(const char *a, const char *b, size_t len) noexcept;
constexpr bool StartsWith(std::string_view s, char start) noexcept {
	if (!__builtin_is_constant_evaluated()) return notex_character_starts_with(s.data(), s.size(), start);
	return !s.empty() && s.front() == start;
}
