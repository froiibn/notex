// Private Windows UI-thread fixture; never installed in a user profile.
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <cstdio>
#include <cstdlib>
#include <cstdint>
#include <cwchar>
#include <fstream>
#include <string>
#include <string_view>
#include <vector>
#include "PluginInterface.h"
static NppData host{};
static FuncItem command{};
static bool started=false;
static LRESULT edit(HWND editor,UINT message,WPARAM w=0,LPARAM l=0){return SendMessageW(editor,message,w,l);}
static std::string decode(std::string_view text){std::string out;for(size_t i=0;i+1<text.size();i+=2){char pair[3]{text[i],text[i+1],0};out.push_back(static_cast<char>(std::strtoul(pair,nullptr,16)));}return out;}
static std::string hex(std::string_view text){static constexpr char digits[]="0123456789abcdef";std::string out;for(unsigned char c:text){out+=digits[c>>4];out+=digits[c&15];}return out;}
static uint64_t hash(std::string_view text){uint64_t value=14695981039346656037ULL;for(unsigned char c:text){value^=c;value*=1099511628211ULL;}return value;}
static std::string data(HWND editor){const auto length=static_cast<size_t>(edit(editor,SCI_GETLENGTH));std::string text(length+1,'\0');edit(editor,SCI_GETTEXT,text.size(),reinterpret_cast<LPARAM>(text.data()));text.resize(length);return text;}
static std::string tag(HWND editor,int number){const auto length=edit(editor,SCI_GETTAG,number);if(length<0||length>8*1024*1024)return "INVALID";std::string text(static_cast<size_t>(length)+1,'\0');edit(editor,SCI_GETTAG,number,reinterpret_cast<LPARAM>(text.data()));text.resize(static_cast<size_t>(length));return text.size()<=4096?hex(text):"HASH:"+std::to_string(text.size())+":"+std::to_string(hash(text));}
static void row(FILE *out,HWND editor,unsigned id,const char *phase,int iteration,LRESULT found,LRESULT first,LRESULT last,LRESULT status,LRESULT replacement,bool captures){
 const auto text=data(editor);const auto a=captures?tag(editor,1):"-",b=captures?tag(editor,2):"-",c=captures?tag(editor,3):"-";
 std::fprintf(out,"%u\t%s\t%d\t%lld\t%lld\t%lld\t%lld\t%s\t%s\t%s\t%zu\t%llu\t%s\t%lld\n",id,phase,iteration,static_cast<long long>(found),static_cast<long long>(first),static_cast<long long>(last),static_cast<long long>(status),a.c_str(),b.c_str(),c.c_str(),text.size(),static_cast<unsigned long long>(hash(text)),text.size()<=4096?hex(text).c_str():"-",static_cast<long long>(replacement));
}
struct Find{struct Range{intptr_t cpMin,cpMax;}chrg;const char *text;Range result;};
static LRESULT search(HWND editor,int api,unsigned flags,intptr_t first,intptr_t last,const std::string &pattern,intptr_t &matchedFirst,intptr_t &matchedLast){
 edit(editor,SCI_SETSTATUS,0);edit(editor,SCI_SETSEARCHFLAGS,flags);
 if(api==2){edit(editor,SCI_SETTARGETRANGE,static_cast<WPARAM>(first),last);const auto found=edit(editor,SCI_SEARCHINTARGET,pattern.size(),reinterpret_cast<LPARAM>(pattern.c_str()));matchedFirst=edit(editor,SCI_GETTARGETSTART);matchedLast=edit(editor,SCI_GETTARGETEND);return found;}
 Find find{{first,last},pattern.c_str(),{-777,-778}};
 const auto found=edit(editor,api==0?2150:SCI_FINDTEXTFULL,flags,reinterpret_cast<LPARAM>(&find));matchedFirst=find.result.cpMin;matchedLast=find.result.cpMax;return found;
}
static void run(){
 wchar_t request[32768]{},result[32768]{};GetEnvironmentVariableW(L"NOTEX_REGEX_LIVE_REQUEST",request,32768);GetEnvironmentVariableW(L"NOTEX_REGEX_LIVE_RESULT",result,32768);
 std::ifstream input(request);FILE *out=_wfopen(result,L"wb");if(!out)return;
 const HWND editor=host._scintillaMainHandle;
 std::string line;
 while(std::getline(input,line)){
  if(!line.empty()&&line.back()=='\r')line.pop_back();std::vector<std::string> fields;size_t start=0;for(;;){const auto end=line.find('\t',start);fields.push_back(line.substr(start,end==std::string::npos?end:end-start));if(end==std::string::npos)break;start=end+1;}if(fields.size()!=11){std::fprintf(out,"ERROR\trequest fields\n");break;}
  const unsigned id=std::strtoul(fields[0].c_str(),nullptr,10),flags=std::strtoul(fields[2].c_str(),nullptr,10);const int cp=std::atoi(fields[1].c_str()),steps=std::atoi(fields[5].c_str()),api=std::atoi(fields[6].c_str());const bool replace=fields[7]=="1";
  intptr_t first=static_cast<intptr_t>(std::strtoll(fields[3].c_str(),nullptr,10)),last=static_cast<intptr_t>(std::strtoll(fields[4].c_str(),nullptr,10));const bool backward=first>last;
  const auto pattern=decode(fields[8]),text=decode(fields[9]),replacement=decode(fields[10]);
  edit(editor,SCI_SETREADONLY,0);edit(editor,SCI_SETUNDOCOLLECTION,0);edit(editor,SCI_CLEARALL);edit(editor,SCI_SETCODEPAGE,cp);edit(editor,SCI_ADDTEXT,text.size(),reinterpret_cast<LPARAM>(text.data()));edit(editor,SCI_SETUNDOCOLLECTION,1);edit(editor,SCI_EMPTYUNDOBUFFER);edit(editor,SCI_SETSAVEPOINT);
  int replaced=0;
  for(int iteration=0;iteration<steps;++iteration){
   intptr_t matchFirst=0,matchLast=0;const auto found=search(editor,api,flags,first,last,pattern,matchFirst,matchLast);const auto status=edit(editor,SCI_GETSTATUS);
   row(out,editor,id,"find",iteration,found,matchFirst,matchLast,status,-1,found>=0);
   if(found<0)break;
   if(replace){edit(editor,SCI_SETTARGETRANGE,matchFirst,matchLast);const auto changed=edit(editor,SCI_REPLACETARGETRE,replacement.size(),reinterpret_cast<LPARAM>(replacement.c_str()));++replaced;row(out,editor,id,"replace",iteration,found,edit(editor,SCI_GETTARGETSTART),edit(editor,SCI_GETTARGETEND),edit(editor,SCI_GETSTATUS),changed,false);first=backward?matchFirst:edit(editor,SCI_GETTARGETEND);last=backward?0:edit(editor,SCI_GETLENGTH);}
   else{first=backward?matchFirst:matchLast;}
  }
  while(replaced-->0)edit(editor,SCI_UNDO);
  row(out,editor,id,"undo",0,-1,0,0,edit(editor,SCI_GETSTATUS),-1,false);
  intptr_t matchFirst=0,matchLast=0;first=static_cast<intptr_t>(std::strtoll(fields[3].c_str(),nullptr,10));last=static_cast<intptr_t>(std::strtoll(fields[4].c_str(),nullptr,10));const auto found=search(editor,api,flags,first,last,pattern,matchFirst,matchLast);row(out,editor,id,"postundo",0,found,matchFirst,matchLast,edit(editor,SCI_GETSTATUS),-1,found>=0);
  std::fflush(out);
 }
 std::fclose(out);edit(editor,SCI_SETSAVEPOINT);PostMessageW(host._nppHandle,WM_CLOSE,0,0);
}
static void CALLBACK tick(HWND,UINT,UINT_PTR timer,DWORD){KillTimer(nullptr,timer);run();}
extern "C" __declspec(dllexport) BOOL isUnicode(){return TRUE;}
extern "C" __declspec(dllexport) const wchar_t *getName(){return L"Regex Live Fixture";}
extern "C" __declspec(dllexport) void setInfo(NppData value){host=value;std::wcscpy(command._itemName,L"Private regex fixture");command._pFunc=run;}
extern "C" __declspec(dllexport) FuncItem *getFuncsArray(int *count){*count=1;return &command;}
extern "C" __declspec(dllexport) void beNotified(SCNotification *note){if(note->nmhdr.code==NPPN_READY&&!started){started=true;SetTimer(nullptr,0,30,tick);}}
extern "C" __declspec(dllexport) LRESULT messageProc(UINT,WPARAM,LPARAM){return TRUE;}
