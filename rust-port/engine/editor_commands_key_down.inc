	struct Context {Editor &editor;std::exception_ptr failure;} context{*this,{}};
	const auto callback=+[](void *opaque,unsigned int operation,ptrdiff_t a,ptrdiff_t b,ptrdiff_t *output) noexcept {
		auto &context=*static_cast<Context *>(opaque);auto &editor=context.editor;
		try {
			switch(operation) {
			case 44:editor.DwellEnd(false);break;
			case 45:*output=static_cast<int>(editor.kmap.Find(static_cast<Keys>(a),static_cast<KeyMod>(b)));break;
			case 46:*output=static_cast<int>(editor.WndProc(static_cast<Message>(a),0,0));break;
			case 47:*output=editor.KeyDefault(static_cast<Keys>(a),static_cast<KeyMod>(b));break;
			default:return false;
			}
			return true;
		} catch (...) {context.failure=std::current_exception();return false;}
	};
	const int result=notex_editor_key_down(&context,static_cast<int>(key),static_cast<int>(modifiers),consumed,callback);
	if(context.failure)std::rethrow_exception(context.failure);
	return result;
