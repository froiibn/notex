case 0:{const char *value=state.DescribeWordListSets();return value?std::string(value):"<null>";}
case 1:return std::to_string(static_cast<int>(state.GetIdentifier()));
case 2:{const char *value=state.GetName();return value?std::string(value):"<null>";}
case 3:return std::to_string(reinterpret_cast<ptrdiff_t>(state.PrivateCall(7, reinterpret_cast<void *>(uintptr_t(123)))));
case 4:{const char *value=state.PropertyNames();return value?std::string(value):"<null>";}
case 5:return std::to_string(static_cast<int>(state.PropertyType("name")));
case 6:{const char *value=state.DescribeProperty("name");return value?std::string(value):"<null>";}
case 7:{const char *value=state.PropGet("key");return value?std::string(value):"<null>";}
case 8:return std::to_string(static_cast<int>(state.LineEndTypesSupported()));
case 9:return std::to_string(static_cast<int>(state.AllocateSubStyles(3, 4)));
case 10:return std::to_string(static_cast<int>(state.SubStylesStart(3)));
case 11:return std::to_string(static_cast<int>(state.SubStylesLength(3)));
case 12:return std::to_string(static_cast<int>(state.StyleFromSubStyle(8)));
case 13:return std::to_string(static_cast<int>(state.PrimaryStyleFromStyle(9)));
case 14:return std::to_string(static_cast<int>(state.DistanceToSecondaryStyles()));
case 15:{const char *value=state.GetSubStyleBases();return value?std::string(value):"<null>";}
case 16:return std::to_string(static_cast<int>(state.NamedStyles()));
case 17:{const char *value=state.NameOfStyle(9);return value?std::string(value):"<null>";}
case 18:{const char *value=state.TagsOfStyle(9);return value?std::string(value):"<null>";}
case 19:{const char *value=state.DescriptionOfStyle(9);return value?std::string(value):"<null>";}
case 20:state.SetWordList(2, "words");return std::string{};
case 21:state.PropSet("key", "value");return std::string{};
case 22:state.SetIdentifiers(9, "identifiers");return std::string{};
case 23:state.FreeSubStyles();return std::string{};
case 24:return std::to_string(static_cast<int>(state.PropGetInt("key", -11)));
