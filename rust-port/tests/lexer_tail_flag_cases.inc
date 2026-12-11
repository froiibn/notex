namespace Original_python{static unsigned PureFlags0(){const unsigned flags = (options.stringsU ? 1u : 0u) | (options.stringsB ? 2u : 0u) |
		(options.stringsF ? 4u : 0u) | (options.stringsT ? 8u : 0u) |
		(options.stringsOverNewline ? 16u : 0u) | (options.keywords2NoSubIdentifiers ? 32u : 0u) |
		(options.unicodeIdentifiers ? 64u : 0u) | (options.base2or8Literals ? 128u : 0u) |
		(options.pep701StringsF ? 256u : 0u);return flags;}}
namespace Port_python{static unsigned PureFlags0(){const unsigned flags =notex_lexer_tail_pack(std::array<unsigned,9>{static_cast<unsigned>(options.stringsU),static_cast<unsigned>(options.stringsB),static_cast<unsigned>(options.stringsF),static_cast<unsigned>(options.stringsT),static_cast<unsigned>(options.stringsOverNewline),static_cast<unsigned>(options.keywords2NoSubIdentifiers),static_cast<unsigned>(options.unicodeIdentifiers),static_cast<unsigned>(options.base2or8Literals),static_cast<unsigned>(options.pep701StringsF)}.data(),9);return flags;}}
namespace Original_rust{static RustFoldOptions PureFlags(){const unsigned flags = (options.foldSyntaxBased ? 1u : 0u) |
		(options.foldComment && options.foldCommentMultiline ? 2u : 0u) |
		(options.foldComment && options.foldCommentExplicit ? 4u : 0u) |
		(options.foldExplicitAnywhere ? 8u : 0u) |
		(options.foldCompact ? 16u : 0u) |
		(options.foldAtElse ? 32u : 0u);
	const bool explicitMarkers = !options.foldExplicitStart.empty() && !options.foldExplicitEnd.empty();
	const RustFoldOptions foldOptions {flags,
		explicitMarkers ? options.foldExplicitStart.c_str() : nullptr,
		explicitMarkers ? options.foldExplicitEnd.c_str() : nullptr};
	return foldOptions;}}
namespace Port_rust{static RustFoldOptions PureFlags(){const unsigned policyInputs[]={static_cast<unsigned>(options.foldSyntaxBased),static_cast<unsigned>(options.foldComment),static_cast<unsigned>(options.foldCommentMultiline),static_cast<unsigned>(options.foldCommentExplicit),static_cast<unsigned>(options.foldExplicitAnywhere),static_cast<unsigned>(options.foldCompact),static_cast<unsigned>(options.foldAtElse),0,0};NotexCppFold policyResult{};notex_cpp_fold_flags(policyInputs,options.foldExplicitStart.c_str(),options.foldExplicitStart.size(),options.foldExplicitEnd.c_str(),options.foldExplicitEnd.size(),&policyResult);const RustFoldOptions foldOptions{policyResult.flags,policyResult.start,policyResult.end};
return foldOptions;}}
static bool ExhaustiveFlags(int&count){

for(unsigned mask=0;mask<512;mask++){Original_python::options.stringsU=Port_python::options.stringsU=(mask>>0)&1;Original_python::options.stringsB=Port_python::options.stringsB=(mask>>1)&1;Original_python::options.stringsF=Port_python::options.stringsF=(mask>>2)&1;Original_python::options.stringsT=Port_python::options.stringsT=(mask>>3)&1;Original_python::options.stringsOverNewline=Port_python::options.stringsOverNewline=(mask>>4)&1;Original_python::options.keywords2NoSubIdentifiers=Port_python::options.keywords2NoSubIdentifiers=(mask>>5)&1;Original_python::options.unicodeIdentifiers=Port_python::options.unicodeIdentifiers=(mask>>6)&1;Original_python::options.base2or8Literals=Port_python::options.base2or8Literals=(mask>>7)&1;Original_python::options.pep701StringsF=Port_python::options.pep701StringsF=(mask>>8)&1;if(Original_python::PureFlags0()!=Port_python::PureFlags0())return false;count++;}
for(unsigned mask=0;mask<128;mask++)for(unsigned markers=0;markers<4;markers++){Original_rust::options.foldSyntaxBased=Port_rust::options.foldSyntaxBased=(mask>>0)&1;Original_rust::options.foldComment=Port_rust::options.foldComment=(mask>>1)&1;Original_rust::options.foldCommentMultiline=Port_rust::options.foldCommentMultiline=(mask>>2)&1;Original_rust::options.foldCommentExplicit=Port_rust::options.foldCommentExplicit=(mask>>3)&1;Original_rust::options.foldExplicitAnywhere=Port_rust::options.foldExplicitAnywhere=(mask>>4)&1;Original_rust::options.foldCompact=Port_rust::options.foldCompact=(mask>>5)&1;Original_rust::options.foldAtElse=Port_rust::options.foldAtElse=(mask>>6)&1;Original_rust::options.foldExplicitStart=Port_rust::options.foldExplicitStart=markers&1?"start":"";Original_rust::options.foldExplicitEnd=Port_rust::options.foldExplicitEnd=markers&2?"end":"";auto a=Original_rust::PureFlags();auto b=Port_rust::PureFlags();if(a.flags!=b.flags||(!a.explicitStart)!=(!b.explicitStart)||(!a.explicitEnd)!=(!b.explicitEnd)||Hash(a.explicitStart)!=Hash(b.explicitStart)||Hash(a.explicitEnd)!=Hash(b.explicitEnd))return false;count++;}
return true;}
