extern "C" {
void notex_subword_construct(const void *);
void notex_subword_drop(const void *) noexcept;
void notex_subword_copy(const void *, const void *);
void notex_subword_move(const void *, const void *);
void notex_subword_clear(const void *) noexcept;
void notex_subword_remove(const void *, int) noexcept;
int notex_subword_value(const void *, const char *, size_t) noexcept;
void notex_subword_identifiers(const void *, int, const char *, bool);
int notex_substyle_last(int, int) noexcept;
bool notex_substyle_includes(int, int, int) noexcept;
struct NotexSubStyle { int first, length, base; };
using NotexReadStyle = void (*)(const void *, size_t, NotexSubStyle *) noexcept;
using NotexCreateStyle = bool (*)(void *, int) noexcept;
using NotexClearStyle = void (*)(void *, size_t) noexcept;
void notex_substyle_construct(void *, const char *, NotexCreateStyle);
int notex_substyle_block_base(const char *, int, int) noexcept;
int notex_substyle_block_style(const void *, size_t, int, NotexReadStyle) noexcept;
bool notex_substyle_allocate(int, int, int, int, int, int *, int *) noexcept;
int notex_substyle_bound(const void *, size_t, bool, NotexReadStyle) noexcept;
void notex_substyle_free(void *, size_t, NotexClearStyle) noexcept;
size_t notex_substyle_classifier(int) noexcept;
}

class WordClassifier {
	int baseStyle;
	int firstStyle = 0;
	int lenStyles = 0;
	using WordStyleMap = std::map<std::string, int, std::less<>>;
	WordStyleMap wordToStyle; // Empty native storage retained for class layout.
public:
	explicit WordClassifier(int baseStyle_) : baseStyle(baseStyle_) { notex_subword_construct(this); }
	WordClassifier(const WordClassifier &other) : baseStyle(other.baseStyle), firstStyle(other.firstStyle), lenStyles(other.lenStyles), wordToStyle(other.wordToStyle) { notex_subword_copy(this, &other); }
	WordClassifier(WordClassifier &&other) noexcept(std::is_nothrow_move_constructible_v<WordStyleMap>) : baseStyle(other.baseStyle), firstStyle(other.firstStyle), lenStyles(other.lenStyles), wordToStyle(std::move(other.wordToStyle)) { notex_subword_move(this, &other); }
	WordClassifier &operator=(const WordClassifier &other) {
		if (this != &other) { baseStyle = other.baseStyle; firstStyle = other.firstStyle; lenStyles = other.lenStyles; wordToStyle = other.wordToStyle; notex_subword_copy(this, &other); }
		return *this;
	}
	WordClassifier &operator=(WordClassifier &&other) noexcept(std::is_nothrow_move_assignable_v<WordStyleMap>) {
		if (this != &other) { baseStyle = other.baseStyle; firstStyle = other.firstStyle; lenStyles = other.lenStyles; wordToStyle = std::move(other.wordToStyle); notex_subword_move(this, &other); }
		return *this;
	}
	~WordClassifier() { notex_subword_drop(this); }
	void Allocate(int firstStyle_, int lenStyles_) noexcept { firstStyle = firstStyle_; lenStyles = lenStyles_; notex_subword_clear(this); }
	[[nodiscard]] int Base() const noexcept { return baseStyle; }
	[[nodiscard]] int Start() const noexcept { return firstStyle; }
	[[nodiscard]] int Last() const noexcept { return notex_substyle_last(firstStyle, lenStyles); }
	[[nodiscard]] int Length() const noexcept { return lenStyles; }
	void Clear() noexcept { firstStyle = 0; lenStyles = 0; notex_subword_clear(this); }
	[[nodiscard]] int ValueFor(std::string_view s) const { return notex_subword_value(this, s.data(), s.size()); }
	[[nodiscard]] bool IncludesStyle(int style) const noexcept { return notex_substyle_includes(firstStyle, lenStyles, style); }
	void RemoveStyle(int style) noexcept { notex_subword_remove(this, style); }
	void SetIdentifiers(int style, const char *identifiers, bool lowerCase) { notex_subword_identifiers(this, style, identifiers, lowerCase); }
};

constexpr int SubStylesFirst = 0x80;
constexpr int SubStylesAvailable = 0x40;

class SubStyles {
	int classifications = 0;
	const char *baseStyles;
	int styleFirst;
	int stylesAvailable;
	int secondaryDistance;
	int allocated = 0;
	std::vector<WordClassifier> classifiers;
	[[nodiscard]] int BlockFromBaseStyle(int baseStyle) const noexcept { return notex_substyle_block_base(baseStyles, classifications, baseStyle); }
	[[nodiscard]] int BlockFromStyle(int style) const noexcept { return notex_substyle_block_style(this, classifiers.size(), style, Read); }
	static void Read(const void *context, size_t index, NotexSubStyle *result) noexcept {
		const auto &entry = static_cast<const SubStyles *>(context)->classifiers[index];
		*result = {entry.Start(), entry.Length(), entry.Base()};
	}
	static void Clear(void *context, size_t index) noexcept { static_cast<SubStyles *>(context)->classifiers[index].Clear(); }
	struct Construction { SubStyles *self; std::exception_ptr error; };
	static bool Create(void *context, int base) noexcept {
		auto &construction = *static_cast<Construction *>(context);
		try { construction.self->classifiers.emplace_back(base); ++construction.self->classifications; return true; }
		catch (...) { construction.error = std::current_exception(); return false; }
	}
public:
	explicit SubStyles(const char *baseStyles_, int styleFirst_=SubStylesFirst, int stylesAvailable_=SubStylesAvailable, int secondaryDistance_=0) : baseStyles(baseStyles_), styleFirst(styleFirst_), stylesAvailable(stylesAvailable_), secondaryDistance(secondaryDistance_) {
		Construction construction{this, {}};
		notex_substyle_construct(&construction, baseStyles, Create);
		if (construction.error) std::rethrow_exception(construction.error);
	}
	[[nodiscard]] int Allocate(int styleBase, int numberStyles) noexcept {
		const int block = BlockFromBaseStyle(styleBase);
		int start = 0;
		if (!notex_substyle_allocate(block, allocated, numberStyles, stylesAvailable, styleFirst, &start, &allocated)) return -1;
		classifiers[block].Allocate(start, numberStyles);
		return start;
	}
	[[nodiscard]] int Start(int styleBase) noexcept { const int block = BlockFromBaseStyle(styleBase); return block >= 0 ? classifiers[block].Start() : -1; }
	[[nodiscard]] int Length(int styleBase) noexcept { const int block = BlockFromBaseStyle(styleBase); return block >= 0 ? classifiers[block].Length() : 0; }
	[[nodiscard]] int BaseStyle(int subStyle) const noexcept { const int block = BlockFromStyle(subStyle); return block >= 0 ? classifiers[block].Base() : subStyle; }
	[[nodiscard]] int DistanceToSecondaryStyles() const noexcept { return secondaryDistance; }
	[[nodiscard]] int FirstAllocated() const noexcept { return notex_substyle_bound(this, classifiers.size(), false, Read); }
	[[nodiscard]] int LastAllocated() const noexcept { return notex_substyle_bound(this, classifiers.size(), true, Read); }
	void SetIdentifiers(int style, const char *identifiers, bool lowerCase=false) { const int block = BlockFromStyle(style); if (block >= 0) classifiers[block].SetIdentifiers(style, identifiers, lowerCase); }
	void Free() noexcept { allocated = 0; notex_substyle_free(this, classifiers.size(), Clear); }
	[[nodiscard]] const WordClassifier &Classifier(int baseStyle) const noexcept { return classifiers[notex_substyle_classifier(BlockFromBaseStyle(baseStyle))]; }
};
