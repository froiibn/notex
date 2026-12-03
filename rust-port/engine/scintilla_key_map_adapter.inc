namespace {
struct NotexKeyBinding { int key, modifiers; unsigned int message; };
using NotexReadBinding = void (*)(const void *, size_t, NotexKeyBinding *) noexcept;
using NotexAssignBinding = bool (*)(void *, const NotexKeyBinding *) noexcept;
extern "C" void notex_key_map_initialize(void *, NotexReadBinding, NotexAssignBinding) noexcept;
extern "C" unsigned int notex_key_map_result(bool, unsigned int) noexcept;
}

KeyMap::KeyMap() {
	struct Context { KeyMap &map; const KeyToCommand *bindings; std::exception_ptr error; } context{*this, MapDefault, {}};
	const auto read = +[](const void *opaque, size_t index, NotexKeyBinding *output) noexcept {
		const auto &binding = static_cast<const Context *>(opaque)->bindings[index];
		*output = {static_cast<int>(binding.key), static_cast<int>(binding.modifiers), static_cast<unsigned int>(binding.msg)};
	};
	const auto assign = +[](void *opaque, const NotexKeyBinding *binding) noexcept {
		auto &context = *static_cast<Context *>(opaque);
		return GuardEngineCallback(context.error, false, [&]() {
			context.map.AssignCmdKey(static_cast<Keys>(binding->key), static_cast<KeyMod>(binding->modifiers), static_cast<Message>(binding->message));
			return true;
		});
	};
	notex_key_map_initialize(&context, read, assign);
	if (context.error) std::rethrow_exception(context.error);
}
void KeyMap::Clear() noexcept { kmap.clear(); }
void KeyMap::AssignCmdKey(Keys key, KeyMod modifiers, Message msg) { kmap[KeyModifiers(key, modifiers)] = msg; }
Message KeyMap::Find(Keys key, KeyMod modifiers) const {
	const auto entry = kmap.find(KeyModifiers(key, modifiers));
	const bool found = entry != kmap.end();
	return static_cast<Message>(notex_key_map_result(found, found ? static_cast<unsigned int>(entry->second) : 0));
}
const std::map<KeyModifiers, Message> &KeyMap::GetKeyMap() const noexcept { return kmap; }
