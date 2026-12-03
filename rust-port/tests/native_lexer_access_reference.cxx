// Untouched headers + sources form the independent oracle. Product headers are
// generated declarations, retaining the same class layout and document ABI.
#include <algorithm>
#include <array>
#include <cassert>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <functional>
#include <map>
#include <stdexcept>
#include <string>
#include <string_view>
#include <tuple>
#include <vector>
#include "ILexer.h"
#include "Scintilla.h"
#include "PropSetSimple.h"
#include "LexAccessor.h"
#include "Accessor.h"
#include "StyleContext.h"
#include "TestDocument.h"
#undef PROPSETSIMPLE_H
#undef LEXACCESSOR_H
#undef ACCESSOR_H
#undef STYLECONTEXT_H
#define Lexilla NotexReferenceLexilla
#include "../../lexilla/lexlib/PropSetSimple.h"
#include "../../lexilla/lexlib/LexAccessor.h"
#include "../../lexilla/lexlib/Accessor.h"
#include "../../lexilla/lexlib/StyleContext.h"
#undef Lexilla

namespace {
namespace Original = NotexReferenceLexilla;
using Event = std::array<ptrdiff_t, 3>;
struct Document : TestDocument {
    std::string bytes;
    int page;
    std::vector<ptrdiff_t> lines{0};
    mutable std::vector<Event> trace;
    mutable int fail = -1;
    std::function<void()> observe;
    std::map<ptrdiff_t, int> levels;
    explicit Document(std::string input, int encoding=65001) : bytes(std::move(input)), page(encoding) {
        Set(bytes);
        for (size_t pos=0; pos<bytes.size();) {
            size_t width=0;
            if (bytes[pos]=='\r') width=pos+1<bytes.size() && bytes[pos+1]=='\n' ? 2 : 1;
            else if (bytes[pos]=='\n') width=1;
            else if (page==65001 && bytes.compare(pos, 3, "\xe2\x80\xa8")==0) width=3;
            else if (page==65001 && bytes.compare(pos, 3, "\xe2\x80\xa9")==0) width=3;
            if (width) { pos+=width; lines.push_back(pos); } else ++pos;
        }
    }
    void Hit(ptrdiff_t op, ptrdiff_t first, ptrdiff_t second=0) const {
        trace.push_back({op,first,second});
        if(observe) observe();
        if (fail==0) throw std::runtime_error("injected document failure");
        if (fail>0) --fail;
    }
    int SCI_METHOD CodePage() const override { return page; }
    ptrdiff_t SCI_METHOD LineFromPosition(ptrdiff_t position) const override {
        Hit(1,position);
        return std::max<ptrdiff_t>(0,std::upper_bound(lines.begin(),lines.end(),position)-lines.begin()-1);
    }
    ptrdiff_t SCI_METHOD LineStart(ptrdiff_t line) const override {
        Hit(2,line); return line<0 ? 0 : static_cast<size_t>(line)<lines.size() ? lines[line] : bytes.size();
    }
    ptrdiff_t SCI_METHOD LineEnd(ptrdiff_t line) const override {
        Hit(3,line);
        if (line<0 || static_cast<size_t>(line)+1>=lines.size()) return bytes.size();
        size_t end=lines[line+1];
        if (end>0 && bytes[end-1]=='\n') { --end; if(end>0 && bytes[end-1]=='\r') --end; }
        else if(end>0 && bytes[end-1]=='\r') --end;
        else if(end>=3) end-=3;
        return end;
    }
    void SCI_METHOD GetCharRange(char *buffer, ptrdiff_t position, ptrdiff_t length) const override {
        Hit(6,position,length); TestDocument::GetCharRange(buffer,position,length);
    }
    int SCI_METHOD GetCharacterAndWidth(ptrdiff_t position, ptrdiff_t *width) const override {
        int result=0;
        ptrdiff_t count=1;
        if (page==65001) { result=TestDocument::GetCharacterAndWidth(position,&count); }
        else if (position>=0 && static_cast<size_t>(position)<bytes.size()) {
            const unsigned char ch=bytes[position]; result=ch;
            if (page!=1252 && ch>=0x81 && static_cast<size_t>(position)+1<bytes.size()) {
                count=2; result=0x10000+(ch<<8)+static_cast<unsigned char>(bytes[position+1]);
            }
        }
        if(width) *width=count;
        Hit(4,position,width!=nullptr); return result;
    }
    ptrdiff_t SCI_METHOD GetRelativePosition(ptrdiff_t position, ptrdiff_t offset) const override {
        Hit(5,position,offset);
        if (page==65001) return TestDocument::GetRelativePosition(position,offset);
        if (page==1252) return position+offset<0 ? -1 : position+offset;
        std::vector<ptrdiff_t> starts;
        for (size_t pos=0;pos<bytes.size();) { starts.push_back(pos); pos+=static_cast<unsigned char>(bytes[pos])>=0x81 && pos+1<bytes.size() ? 2 : 1; }
        starts.push_back(bytes.size());
        auto found=std::lower_bound(starts.begin(),starts.end(),position);
        ptrdiff_t index=found-starts.begin()+offset;
        return index<0 ? -1 : static_cast<size_t>(index)<starts.size() ? starts[index] : bytes.size()+(index-starts.size()+1);
    }
    void SCI_METHOD StartStyling(ptrdiff_t position) override { Hit(8,position); TestDocument::StartStyling(position); }
    bool SCI_METHOD SetStyles(ptrdiff_t count,const char *style) override {
        Hit(9,count); return TestDocument::SetStyles(count,style);
    }
    bool SCI_METHOD SetStyleFor(ptrdiff_t count,char style) override {
        Hit(10,count,static_cast<unsigned char>(style)); return TestDocument::SetStyleFor(count,style);
    }
    int SCI_METHOD GetLevel(ptrdiff_t line) const override {
        Hit(11,line); auto it=levels.find(line); return it==levels.end() ? 0x400 : it->second;
    }
    int SCI_METHOD SetLevel(ptrdiff_t line,int level) override {
        Hit(12,line,level); return levels[line]=level;
    }
};
template <typename A,typename B> bool SameStyles(A &a,B &b,size_t length) {
    for(size_t i=0;i<length;++i) if(a.StyleAt(i)!=b.StyleAt(i)) return false;
    return true;
}
template <typename A,typename B> bool SameCursor(A &a,B &b) {
    return std::tie(a.currentPos,a.currentLine,a.lineEnd,a.lineStartNext,a.atLineStart,a.atLineEnd,a.state,a.chPrev,a.ch,a.width,a.chNext,a.widthNext)
        == std::tie(b.currentPos,b.currentLine,b.lineEnd,b.lineStartNext,b.atLineStart,b.atLineEnd,b.state,b.chPrev,b.ch,b.width,b.chNext,b.widthNext)
        && a.More()==b.More() && a.MatchLineEnd()==b.MatchLineEnd() && a.LengthCurrent()==b.LengthCurrent();
}
bool Ranges() {
    std::string input(9007,'x');
    for(size_t i=0;i<input.size();++i) input[i]=static_cast<char>(i%256);
    Document a(input,1252), b(input,1252); Lexilla::LexAccessor x(&a); Original::LexAccessor y(&b);
    for(ptrdiff_t position : {-7,0,1,3998,3999,4000,4501,8999,9007,9010}) {
        for(char fallback : {' ', '\0', static_cast<char>(0xff)}) if(x.SafeGetCharAt(position,fallback)!=y.SafeGetCharAt(position,fallback)) return false;
        for(size_t start : {size_t(0),size_t(3),size_t(3499),size_t(3999),size_t(4000),size_t(8999),input.size()}) {
            for(size_t length : {size_t(0),size_t(1),size_t(17),size_t(4001),size_t(10000)}) {
                const size_t end=std::min(start+length,input.size());
                for(size_t capacity : {size_t(1),size_t(2),size_t(17),size_t(4002)}) {
                    std::vector<char> first(capacity+2,'!'),second=first;
                    x.GetRange(start,end,first.data()+1,capacity); y.GetRange(start,end,second.data()+1,capacity);
                    if(first!=second) return false;
                    x.GetRangeLowered(start,end,first.data()+1,capacity); y.GetRangeLowered(start,end,second.data()+1,capacity);
                    if(first!=second) return false;
                }
                if(x.GetRange(start,end)!=y.GetRange(start,end) || x.GetRangeLowered(start,end)!=y.GetRangeLowered(start,end)) return false;
            }
        }
    }
    for(ptrdiff_t position : {-2,0,1,63,64,65,3999,8999,9007}) {
        for(const std::string &pattern : {std::string(),std::string("aBc"),std::string("ABC"),std::string("abc"),std::string("\0\xff",2),input.substr(63,7)}) {
            if(x.Match(position,std::string_view(pattern))!=y.Match(position,std::string_view(pattern)) ||
                x.Match(position,pattern.c_str())!=y.Match(position,pattern.c_str()) ||
                x.MatchIgnoreCase(position,pattern.c_str())!=y.MatchIgnoreCase(position,pattern.c_str())) return false;
        }
    }
    if(a.trace!=b.trace) return false;
    char untouched='!'; x.GetRange(0,4,&untouched,0); if(untouched!='!') return false;
    x.GetRange(9008,2,&untouched,1); if(untouched!=0 || !x.GetRange(9008,2).empty()) return false;
    for(int initial : {0,0x400,0x2000,0x1000,0x7fffffff}) for(int next : {0,0x400,0x401,0x7fffffff})
        for(bool white : {false,true}) for(bool permitted : {false,true})
            if(Lexilla::FoldLevelFlags(initial,next,white,permitted)!=Original::FoldLevelFlags(initial,next,white,permitted)) return false;
    x.SetLevelIfDifferent(0,0x400); y.SetLevelIfDifferent(0,0x400);
    x.SetLevelIfDifferent(0,0x2401); y.SetLevelIfDifferent(0,0x2401);
    return a.trace==b.trace;
}
template <typename Access> bool Comment(Access &accessor,ptrdiff_t pos,ptrdiff_t length) {
    return length>0 && accessor.SafeGetCharAt(pos)=='#';
}
bool Indents() {
    std::vector<std::string> whitespace={""," ","\t"," \t","\t ","   \t ","        ","\t\t"," \t\t "};
    for(const auto &previous : whitespace) for(const auto &current : whitespace) for(const auto tail : {"code","#comment","","\r"}) {
        std::string input=previous+"first\n"+current+tail+"\n";
        Document a(input),b(input); Lexilla::PropSetSimple props; Original::PropSetSimple original;
        Lexilla::Accessor x(&a,&props); Original::Accessor y(&b,&original);
        for(ptrdiff_t line=0;line<3;++line) for(bool comments : {false,true}) {
            int first=-1,second=-1;
            int actual=x.IndentAmount(line,&first,comments ? Comment<Lexilla::Accessor> : nullptr);
            int expected=y.IndentAmount(line,&second,comments ? Comment<Original::Accessor> : nullptr);
            if(actual!=expected || first!=second || a.trace!=b.trace) return false;
        }
    }
    return true;
}
bool Styling() {
    const std::string input(17000,'a');
    for(const std::vector<size_t> &chunks : {std::vector<size_t>{1,3998,1,4000,4001,3}, {4000,4000,4000}, {3999,3999,3999}}) {
        Document a(input),b(input); Lexilla::LexAccessor x(&a); Original::LexAccessor y(&b);
        x.StartAt(0); y.StartAt(0); x.StartSegment(0); y.StartSegment(0);
        x.ColourTo(SIZE_MAX,3); y.ColourTo(SIZE_MAX,3);
        size_t position=0; int style=0x1fe;
        for(size_t count : chunks) {
            position+=count; x.ColourTo(position-1,style); y.ColourTo(position-1,style);
            for(ptrdiff_t probe : {ptrdiff_t(0),ptrdiff_t(position-1),ptrdiff_t(position)}) if(x.BufferStyleAt(probe)!=y.BufferStyleAt(probe)) return false;
            if(x.GetStartSegment()!=y.GetStartSegment() || a.trace!=b.trace) return false;
            --style;
        }
        x.Flush(); y.Flush();
        if(a.trace!=b.trace || !SameStyles(a,b,input.size())) return false;
    }
    return true;
}
bool Cursors() {
    for(int page : {1252,65001,932,936,949,950,1361}) {
        const std::string input=page==65001 ? "ABc\r\n한글 é\nX\rY\xe2\x80\xa8Z\xe2\x80\xa9" : std::string("ABc\r\n\x81\x5c\x82\x41\nX\rY",14);
        for(size_t start : {size_t(0),size_t(1),size_t(5),input.size()}) for(size_t length : {size_t(0),size_t(1),input.size()})
            for(int mask : {0xff,0x7f,0x80}) {
                Document a(input,page),b(input,page); Lexilla::PropSetSimple props; Original::PropSetSimple original;
                Lexilla::Accessor x(&a,&props); Original::Accessor y(&b,&original);
                Lexilla::StyleContext first(start,length,0x1234,x,static_cast<char>(mask));
                Original::StyleContext second(start,length,0x1234,y,static_cast<char>(mask));
                for(size_t step=0;step<input.size()+5;++step) {
                    if(!SameCursor(first,second) || a.trace!=b.trace) return false;
                    if(first.More()) {
                        for(ptrdiff_t offset : {0,1,2,1,-1,-2,-1,3}) if(first.GetRelativeCharacter(offset)!=second.GetRelativeCharacter(offset)) return false;
                        for(const char *pattern : {"A","a","abc","AbC","ABc","X","Y"," ","?"}) {
                            if(first.Match(pattern)!=second.Match(pattern) || first.MatchIgnoreCase(pattern)!=second.MatchIgnoreCase(pattern) || first.MatchIgnoreCase2(pattern)!=second.MatchIgnoreCase2(pattern)) return false;
                        }
                        if(step%3==0) {
                            std::array<char,16> one{},two{};
                            first.GetCurrent(one.data(),one.size()); second.GetCurrent(two.data(),two.size()); if(one!=two) return false;
                            first.GetCurrentLowered(one.data(),one.size()); second.GetCurrentLowered(two.data(),two.size()); if(one!=two) return false;
                            std::string oneString,twoString;
                            first.GetCurrentString(oneString,Lexilla::StyleContext::Transform::lower);
                            second.GetCurrentString(twoString,Original::StyleContext::Transform::lower);
                            if(oneString!=twoString) return false;
                        }
                    }
                    if(step%4==0) { first.ForwardSetState(3); second.ForwardSetState(3); }
                    else if(step%4==1) { first.ForwardBytes(2); second.ForwardBytes(2); }
                    else if(step%4==2) { first.Forward(2); second.Forward(2); }
                    else { first.Forward(); second.Forward(); first.ChangeState(9); second.ChangeState(9); }
                }
                std::string sentinelA,sentinelB;
                first.GetCurrentString(sentinelA,Lexilla::StyleContext::Transform::none);
                second.GetCurrentString(sentinelB,Original::StyleContext::Transform::none);
                if(sentinelA!=sentinelB) return false;
                first.Complete(); second.Complete();
                if(!SameCursor(first,second) || a.trace!=b.trace || !SameStyles(a,b,input.size())) return false;
            }
    }
    return true;
}
bool Exceptions() {
    for(int fail=0;fail<15;++fail) {
        Document a("ab\r\n한글\nend"), b(a.bytes); Lexilla::PropSetSimple props; Original::PropSetSimple original;
        Lexilla::Accessor x(&a,&props); Original::Accessor y(&b,&original);
        Lexilla::StyleContext first(0,a.bytes.size(),0,x); Original::StyleContext second(0,b.bytes.size(),0,y);
        using Observation=std::array<ptrdiff_t,6>;
        std::vector<Observation> observedA,observedB;
        a.observe=[&] { observedA.push_back({ptrdiff_t(first.currentPos),first.currentLine,first.lineEnd,first.widthNext,first.chNext,first.atLineStart}); };
        b.observe=[&] { observedB.push_back({ptrdiff_t(second.currentPos),second.currentLine,second.lineEnd,second.widthNext,second.chNext,second.atLineStart}); };
        a.trace.clear(); b.trace.clear(); a.fail=b.fail=fail;
        bool thrownA=false,thrownB=false;
        try { first.Forward(15); } catch(const std::runtime_error &) { thrownA=true; }
        try { second.Forward(15); } catch(const std::runtime_error &) { thrownB=true; }
        if(thrownA!=thrownB || a.trace!=b.trace || observedA!=observedB || !SameCursor(first,second)) return false;
        a.fail=b.fail=-1;
        for(ptrdiff_t offset : {-1,2,-2,1}) if(first.GetRelativeCharacter(offset)!=second.GetRelativeCharacter(offset)) return false;
        if(a.trace!=b.trace || observedA!=observedB) return false;
    }
    return true;
}
}
extern "C" bool notex_compare_lexer_access_reference() {
    try {
        for(auto check : {std::pair{"ranges/cache",Ranges}, {"indentation",Indents}, {"style buffer",Styling}, {"cursor",Cursors}, {"exceptions",Exceptions}}) {
            if(!check.second()) { std::fprintf(stderr,"Lexer access mismatch: %s\n",check.first); return false; }
        }
        std::puts("PASS original lexer ranges/cache, indentation, style buffers, UTF-8/DBCS cursors and exception traces");
        return true;
    } catch(const std::exception &error) { std::fprintf(stderr,"Lexer access exception: %s\n",error.what()); return false; }
}
