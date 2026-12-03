// Standalone acceptance oracle; not a production engine or compatibility claim.
#include <cstdint>
#include <iostream>
#include <sstream>
#include <string>
#include <vector>
#include <windows.h>
#include <boost/regex.hpp>

namespace {
std::string Hex(const std::string &text) {
	std::string output;
	for (size_t index=0;index+1<text.size();index+=2) output.push_back(static_cast<char>(std::stoi(text.substr(index,2),nullptr,16)));
	return output;
}
std::wstring Wide(const std::string &text) {
	const int length=MultiByteToWideChar(CP_UTF8,0,text.data(),static_cast<int>(text.size()),nullptr,0);
	std::wstring output(length,0);
	MultiByteToWideChar(CP_UTF8,0,text.data(),static_cast<int>(text.size()),output.data(),length);
	return output;
}
template<class Char>
void Probe(const std::basic_string<Char> &pattern, const std::basic_string<Char> &text, bool sensitive, bool dot) {
	try {
		boost::basic_regex<Char> regex(pattern,boost::regex::ECMAScript | (sensitive?0:boost::regex::icase));
		boost::match_results<typename std::basic_string<Char>::const_iterator> captures;
		if(!boost::regex_search(text.cbegin(),text.cend(),captures,regex,dot?boost::match_default:boost::match_not_dot_newline)) { std::cout<<"none\n";return; }
		std::cout<<"match";
		for(size_t index=0;index<captures.size();++index) {
			if(captures[index].matched) std::cout<<'\t'<<(captures[index].first-text.cbegin())<<':'<<(captures[index].second-text.cbegin());
			else std::cout<<"\t-1:-1";
		}
		std::cout<<'\n';
	} catch(const boost::regex_error &error) { std::cout<<"error:"<<error.code()<<'\n'; }
	catch(const std::exception &) { std::cout<<"runtime-error\n"; }
}
}
int main() {
	std::string line;
	while(std::getline(std::cin,line)) {
		std::istringstream fields(line); std::string mode,pattern,input,sensitive,dot;
		std::getline(fields,mode,'\t');std::getline(fields,pattern,'\t');std::getline(fields,input,'\t');std::getline(fields,sensitive,'\t');std::getline(fields,dot,'\t');
		if(mode=="wide") Probe(Wide(Hex(pattern)),Wide(Hex(input)),sensitive=="1",dot=="1");
		else Probe(Hex(pattern),Hex(input),sensitive=="1",dot=="1");
	}
}
