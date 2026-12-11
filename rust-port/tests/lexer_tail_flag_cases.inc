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

for(unsigned mask=0;mask<128;mask++)for(unsigned markers=0;markers<4;markers++){Original_rust::options.foldSyntaxBased=Port_rust::options.foldSyntaxBased=(mask>>0)&1;Original_rust::options.foldComment=Port_rust::options.foldComment=(mask>>1)&1;Original_rust::options.foldCommentMultiline=Port_rust::options.foldCommentMultiline=(mask>>2)&1;Original_rust::options.foldCommentExplicit=Port_rust::options.foldCommentExplicit=(mask>>3)&1;Original_rust::options.foldExplicitAnywhere=Port_rust::options.foldExplicitAnywhere=(mask>>4)&1;Original_rust::options.foldCompact=Port_rust::options.foldCompact=(mask>>5)&1;Original_rust::options.foldAtElse=Port_rust::options.foldAtElse=(mask>>6)&1;Original_rust::options.foldExplicitStart=Port_rust::options.foldExplicitStart=markers&1?"start":"";Original_rust::options.foldExplicitEnd=Port_rust::options.foldExplicitEnd=markers&2?"end":"";auto a=Original_rust::PureFlags();auto b=Port_rust::PureFlags();if(a.flags!=b.flags||(!a.explicitStart)!=(!b.explicitStart)||(!a.explicitEnd)!=(!b.explicitEnd)||Hash(a.explicitStart)!=Hash(b.explicitStart)||Hash(a.explicitEnd)!=Hash(b.explicitEnd))return false;count++;}
return true;}
