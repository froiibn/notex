use std::{fs, path::Path};

pub fn generate(repository: &Path, output: &Path) {
    let mut source = fs::read_to_string(repository.join("scintilla/src/ElapsedPeriod.h"))
        .unwrap()
        .replace("\r\n", "\n");
    let declaration = r#"
#ifndef NOTEX_ELAPSED_PERIOD_ABI
#define NOTEX_ELAPSED_PERIOD_ABI
struct NotexElapsedResult { double seconds; bool reset; };
extern "C" NotexElapsedResult notex_elapsed_period_duration(long long,long long,long long,bool) noexcept;
#endif
"#;
    source = source.replace("namespace Scintilla::Internal {", &format!("{declaration}\nnamespace Scintilla::Internal {{"));
    let start = source.find("\t\tconst std::chrono::duration<double> duration =").unwrap();
    let end = start + source[start..].find("\t\treturn duration.count();").unwrap() + "\t\treturn duration.count();".len();
    source.replace_range(start..end, r#"
        static_assert(sizeof(ElapsedClock::duration::rep) <= sizeof(long long));
        const auto result = notex_elapsed_period_duration(
            static_cast<long long>((tpNow-tp).count()),
            ElapsedClock::period::num, ElapsedClock::period::den, reset);
        if (result.reset) tp = tpNow;
        return result.seconds;"#);
    fs::write(output.join("ElapsedPeriod.h"), source).unwrap();
}
