#ifndef NOTEX_EDITOR_NOTIFICATIONS_FFI_H
#define NOTEX_EDITOR_NOTIFICATIONS_FFI_H
static_assert(static_cast<int>(Scintilla::KeyMod::Ctrl)==2&&static_cast<int>(Scintilla::KeyMod::Shift)==1&&Scintilla::MaskFolders==static_cast<int>(0xfe000000));
static_assert(sizeof(Scintilla::NotificationData)==160&&offsetof(Scintilla::NotificationData,text)==48&&offsetof(Scintilla::NotificationData,line)==96&&offsetof(Scintilla::NotificationData,annotationLinesAdded)==136&&offsetof(Scintilla::NotificationData,characterSource)==152);
extern "C"{
struct NotexEditorNotifyFrame{Scintilla::NotificationData notification;double x,y,metric;};
using NotexEditorNotifyCallback=bool(*)(void*,unsigned int,ptrdiff_t,ptrdiff_t,NotexEditorNotifyFrame*,ptrdiff_t*)noexcept;
bool notex_editor_notify(void*,unsigned int,ptrdiff_t,ptrdiff_t,double,double,size_t,ptrdiff_t,NotexEditorNotifyCallback)noexcept;
int notex_editor_update_flags(int,int)noexcept;
}
#endif
