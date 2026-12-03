//! The product selects its own regex factory. Do not compile the unreachable
//! legacy RESearch/std::regex fallback as if it were a required native engine.
pub fn remove(source: &mut String) {
    let start = source.find("\n/**\n * Implementation of RegexSearchBase for the default built-in regular expression engine\n */\nclass BuiltinRegex :")
        .expect("original unused built-in regex implementation");
    let factory = source[start..]
        .find("\n#ifndef SCI_OWNREGEX\n")
        .expect("conditional original fallback factory");
    let tail = &source[start + factory..];
    assert!(tail.contains("return new BuiltinRegex(charClassTable);"));
    assert!(
        tail.trim_end().ends_with("#endif"),
        "review source after fallback factory"
    );
    source.truncate(start);
    *source = source.replace("#include \"RESearch.h\"\n", "");
    source.insert_str(0, "#ifndef SCI_OWNREGEX\n#error notex requires its selected regex factory; legacy fallback is excluded\n#endif\n");
}
