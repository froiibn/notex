// notex OptionSet ABI adapter. Original public interface and native layout:
// lexilla/lexlib/OptionSet.h, Copyright 2010 Neil Hodgson. See lexilla/License.txt.
#ifndef OPTIONSET_H
#define OPTIONSET_H
#include <cstddef>
#include <cstring>
#include <map>
#include <string>
#include <string_view>
#include <type_traits>

extern "C" {
struct NotexOptionPrepared {
    int kind, number;
    const void *member;
    size_t memberSize;
    const char *value;
    size_t length;
};
void notex_options_construct(const void *);
void notex_options_drop(const void *) noexcept;
void notex_options_copy(const void *, const void *);
void notex_options_define(const void *, const char *, int, const void *, size_t, const char *, size_t);
const char *notex_options_query(const void *, const char *, unsigned int) noexcept;
int notex_options_type(const void *, const char *) noexcept;
bool notex_options_prepare(const void *, const char *, const char *, NotexOptionPrepared *);
bool notex_options_number_changed(int, int) noexcept;
bool notex_options_string_changed(const char *, size_t, const char *, size_t) noexcept;
void notex_options_words(const void *, const char *const *);
}
namespace Lexilla {
struct OptionSetInterface {
    [[nodiscard]] virtual const char *PropertyNames() const noexcept = 0;
    [[nodiscard]] virtual int PropertyType(const char *name) const = 0;
    [[nodiscard]] virtual const char *DescribeProperty(const char *name) const = 0;
    [[nodiscard]] virtual const char *PropertyGet(const char *name) const = 0;
    [[nodiscard]] virtual const char *DescribeWordListSets() const noexcept = 0;
};

inline std::string JoinWordListDescriptions(const char *const descriptions[]) {
    struct Temporary {
        Temporary() { notex_options_construct(this); }
        ~Temporary() { notex_options_drop(this); }
    } temporary;
    notex_options_words(&temporary, descriptions);
    return notex_options_query(&temporary, nullptr, 3);
}

template <typename T>
class OptionSet : public OptionSetInterface {
    using Target = T;
    using plcob = bool T::*;
    using plcoi = int T::*;
    using plcos = std::string T::*;
    // Retain these original private storage members for native class layout.
    // They remain empty: Rust owns all live option/description/string storage.
    struct Option {
        int opType;
        union { plcob pb; plcoi pi; plcos ps; };
        std::string value;
        std::string description;
    };
    using OptionMap = std::map<std::string, Option, std::less<>>;
    OptionMap nameToDef;
    std::string names;
    std::string wordLists;

    template <typename Member>
    void Bind(const char *name, int kind, Member member, std::string_view description) {
        notex_options_define(this, name, kind, &member, sizeof(member), description.data(), description.size());
    }
    template <typename Member>
    static Member MemberOf(const NotexOptionPrepared &prepared) noexcept {
        Member member{};
        if (prepared.memberSize == sizeof(member)) std::memcpy(&member, prepared.member, sizeof(member));
        return member;
    }
public:
    OptionSet() { notex_options_construct(this); }
    OptionSet(const OptionSet &other) { notex_options_copy(this, &other); }
    OptionSet &operator=(const OptionSet &other) {
        if (this != &other) notex_options_copy(this, &other);
        return *this;
    }
    virtual ~OptionSet() { notex_options_drop(this); }
    void DefineProperty(const char *name, plcob member, std::string_view description="") {
        Bind(name, SC_TYPE_BOOLEAN, member, description);
    }
    void DefineProperty(const char *name, plcoi member, std::string_view description="") {
        Bind(name, SC_TYPE_INTEGER, member, description);
    }
    void DefineProperty(const char *name, plcos member, std::string_view description="") {
        Bind(name, SC_TYPE_STRING, member, description);
    }
    template <typename E>
    void DefineProperty(const char *name, E T::*member, std::string_view description="") {
        static_assert(std::is_enum_v<E>);
        plcoi integer{};
        static_assert(sizeof(member) == sizeof(integer));
        std::memcpy(&integer, &member, sizeof(member));
        Bind(name, SC_TYPE_INTEGER, integer, description);
    }
    [[nodiscard]] const char *PropertyNames() const noexcept final { return notex_options_query(this, nullptr, 0); }
    [[nodiscard]] int PropertyType(const char *name) const final { return notex_options_type(this, name); }
    [[nodiscard]] const char *DescribeProperty(const char *name) const final { return notex_options_query(this, name, 1); }
    [[nodiscard]] const char *PropertyGet(const char *name) const final { return notex_options_query(this, name, 2); }
    bool PropertySet(T *base, const char *name, const char *value) {
        NotexOptionPrepared prepared{};
        if (!notex_options_prepare(this, name, value, &prepared)) return false;
        // No Rust frame or registry lock is held while accessing native fields.
        switch (prepared.kind) {
        case SC_TYPE_BOOLEAN: {
            const auto member = MemberOf<plcob>(prepared);
            if (member && notex_options_number_changed((*base).*member, prepared.number)) {
                (*base).*member = prepared.number != 0; return true;
            }
            break;
        }
        case SC_TYPE_INTEGER: {
            const auto member = MemberOf<plcoi>(prepared);
            if (member && notex_options_number_changed((*base).*member, prepared.number)) {
                (*base).*member = prepared.number; return true;
            }
            break;
        }
        case SC_TYPE_STRING: {
            const auto member = MemberOf<plcos>(prepared);
            if (member) {
                auto &field = (*base).*member;
                if (notex_options_string_changed(field.data(), field.size(), prepared.value, prepared.length)) {
                    field.assign(prepared.value, prepared.length); return true;
                }
            }
            break;
        }
        }
        return false;
    }
    void DefineWordListSets(const char *const descriptions[]) { notex_options_words(this, descriptions); }
    [[nodiscard]] const char *DescribeWordListSets() const noexcept final { return notex_options_query(this, nullptr, 3); }
};
}
#endif
