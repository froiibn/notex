class SelectionText{
 std::string s;
 void Apply(const NotexSelectionTextFlags&f)noexcept{codePage=f.page;characterSet=static_cast<Scintilla::CharacterSet>(f.characterSet);rectangular=f.rectangular;lineCopy=f.lineCopy;}
 void ResetMetadata()noexcept{NotexSelectionTextFlags f;notex_selection_text_flags(true,0,0,false,false,&f);Apply(f);}
public:
 bool rectangular,lineCopy;int codePage;Scintilla::CharacterSet characterSet;
 SelectionText()noexcept{ResetMetadata();}
 void Clear()noexcept{s.clear();ResetMetadata();}
 void Copy(const std::string&s_,int codePage_,Scintilla::CharacterSet characterSet_,bool rectangular_,bool lineCopy_){s=s_;NotexSelectionTextFlags f;notex_selection_text_flags(false,codePage_,static_cast<int>(characterSet_),rectangular_,lineCopy_,&f);Apply(f);FixSelectionForClipboard();}
 void Copy(const SelectionText&other){Copy(other.s,other.codePage,other.characterSet,other.rectangular,other.lineCopy);}
 const char*Data()const noexcept{return s.c_str();}
 size_t Length()const noexcept{return s.length();}
 std::string_view AsView()const noexcept{return std::string_view(s);}
 size_t LengthWithTerminator()const noexcept{return notex_selection_text_terminated_length(s.length());}
 std::string_view AsViewWithTerminator()const noexcept{return std::string_view(s.c_str(),notex_selection_text_terminated_length(s.length()));}
 bool Empty()const noexcept{return s.empty();}
private:
 void FixSelectionForClipboard(){notex_selection_text_clean(reinterpret_cast<unsigned char*>(s.data()),s.size());}
};
