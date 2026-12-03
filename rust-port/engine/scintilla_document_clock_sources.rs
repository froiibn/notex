use std::{fs, path::Path};
pub fn replace(source: &mut String, output: &Path) {
    let first = source
        .find("\nActionDuration::ActionDuration(")
        .expect("original action duration");
    let end = first
        + source[first..]
            .find("\nconst CharacterExtracted characterEmpty(")
            .expect("end original action duration");
    fs::write(
        output.join("notex_reference_document_clock.inc"),
        &source[first..end],
    )
    .expect("write timing reference");
    fs::write(output.join("notex_document_clock_adapter.inc"), ADAPTER)
        .expect("write timing native fixture");
    source.replace_range(first..end, ADAPTER);
}
const ADAPTER: &str = r#"
namespace {
extern "C" double notex_document_duration_sample(double, double, double, size_t, double) noexcept;
extern "C" size_t notex_document_duration_actions(double, double) noexcept;
}
ActionDuration::ActionDuration(double initial, double minimum, double maximum) noexcept : duration(initial), minDuration(minimum), maxDuration(maximum) {}
void ActionDuration::AddSample(size_t count, double elapsed) noexcept { duration = notex_document_duration_sample(duration, minDuration, maxDuration, count, elapsed); }
double ActionDuration::Duration() const noexcept { return duration; }
size_t ActionDuration::ActionsInAllowedTime(double allowed) const noexcept { return notex_document_duration_actions(duration, allowed); }
"#;
