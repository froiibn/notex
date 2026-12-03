pub const HYPERTEXT_KEYWORDS: &[(usize, &str, &str)] = &[
    (0, "html", "instre1"),
    (1, "javascript", "instre1"),
    (2, "asp", "instre1"),
    (4, "php", "instre1"),
    (5, "html", "instre2"),
];

pub fn keyword_index(lexer: &str, class: &str) -> Option<usize> {
    if matches!(lexer, "cpp" | "objc") {
        return match class {
            "instre1" => Some(0),
            "type1" => Some(1),
            "instre2" => Some(3),
            "type2" => Some(if lexer == "objc" { 4 } else { 2 }),
            _ => None,
        };
    }
    if lexer == "xml" {
        return (class == "instre1").then_some(5);
    }
    match class {
        "instre1" => Some(0),
        "instre2" => Some(1),
        _ => class
            .strip_prefix("type")?
            .parse::<usize>()
            .ok()?
            .checked_add(1)
            .filter(|&slot| slot <= 30),
    }
}
