#ifndef NOTEX_EDITOR_MODIFIED_FFI_H
#define NOTEX_EDITOR_MODIFIED_FFI_H
#include "notex_editor_notifications_ffi.h"
extern "C" void notex_editor_modified(void*,bool,const void*,NotexEditorNotifyCallback)noexcept;
#endif
