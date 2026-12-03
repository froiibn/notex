use std::path::Path;

use super::Encoding;

const SAMPLE_BYTES: usize = 1024;
const XML_SPACE: [char; 4] = [' ', '\t', '\r', '\n'];
// The original built-in XML language extensions in langs.model.xml.
const XML_EXTENSIONS: &str = "xml xaml xsl xslt xsd xul kml svg mxml xsml wsdl xlf xliff xbl sxbl sitemap gml gpx plist slnx targets vcproj vcxproj csproj csxproj vbproj dbproj dproj wxs wixproj ilproj";

// Aliases for the existing code pages from PowerEditor/src/EncodingMapper.cpp.
// GB18030 is distinct from GBK and is left to the standard fallback.
const ALIASES: &[(u16, &str)] = &[
    (65001, "utf-8 utf8"),
    (1250, "windows-1250"),
    (1251, "windows-1251"),
    (1252, "windows-1252"),
    (1253, "windows-1253"),
    (1254, "windows-1254"),
    (1255, "windows-1255"),
    (1256, "windows-1256"),
    (1257, "windows-1257"),
    (1258, "windows-1258"),
    (
        28591,
        "latin1 ISO_8859-1 ISO-8859-1 CP819 IBM819 csISOLatin1 iso-ir-100 l1",
    ),
    (
        28592,
        "latin2 ISO_8859-2 ISO-8859-2 csISOLatin2 iso-ir-101 l2",
    ),
    (
        28593,
        "latin3 ISO_8859-3 ISO-8859-3 csISOLatin3 iso-ir-109 l3",
    ),
    (
        28594,
        "latin4 ISO_8859-4 ISO-8859-4 csISOLatin4 iso-ir-110 l4",
    ),
    (
        28595,
        "cyrillic ISO_8859-5 ISO-8859-5 csISOLatinCyrillic iso-ir-144",
    ),
    (
        28596,
        "arabic ISO_8859-6 ISO-8859-6 csISOLatinArabic iso-ir-127 ASMO-708 ECMA-114",
    ),
    (
        28597,
        "greek ISO_8859-7 ISO-8859-7 csISOLatinGreek greek8 iso-ir-126 ELOT_928 ECMA-118",
    ),
    (
        28598,
        "hebrew ISO_8859-8 ISO-8859-8 csISOLatinHebrew iso-ir-138",
    ),
    (
        28599,
        "latin5 ISO_8859-9 ISO-8859-9 csISOLatin5 iso-ir-148 l5",
    ),
    (28603, "ISO_8859-13 ISO-8859-13"),
    (
        28604,
        "iso-celtic latin8 ISO_8859-14 ISO-8859-14 iso-ir-199",
    ),
    (28605, "Latin-9 ISO_8859-15 ISO-8859-15"),
    (437, "IBM437 cp437 csPC8CodePage437"),
    (720, "IBM720 cp720 oem720"),
    (737, "IBM737 cp737 oem737"),
    (775, "IBM775 cp775 oem775"),
    (850, "IBM850 cp850 oem850"),
    (852, "IBM852 cp852 oem852"),
    (855, "IBM855 cp855 oem855 csIBM855"),
    (857, "IBM857 cp857 oem857"),
    (858, "IBM858 cp858 oem858"),
    (860, "IBM860 cp860 oem860"),
    (861, "IBM861 cp861 oem861"),
    (862, "IBM862 cp862 oem862"),
    (863, "IBM863 cp863 oem863"),
    (865, "IBM865 cp865 oem865"),
    (866, "IBM866 cp866 oem866"),
    (869, "IBM869 cp869 oem869"),
    (950, "big5 csBig5"),
    (936, "gb2312 gbk csGB2312"),
    (932, "Shift_JIS MS_Kanji csShiftJIS csWindows31J"),
    (949, "windows-949 korean"),
    (51949, "euc-kr csEUCKR"),
    (874, "tis-620"),
    (10007, "x-mac-cyrillic xmaccyrillic"),
    (21866, "koi8_u koi8-u"),
    (20866, "koi8_r koi8-r csKOI8R"),
];

pub(super) fn declared(path: &Path, bytes: &[u8]) -> Option<Encoding> {
    let extension = path.extension()?;
    if !XML_EXTENSIONS
        .split_ascii_whitespace()
        .any(|xml| extension.eq_ignore_ascii_case(xml))
    {
        return None;
    }
    let sample = &bytes[..bytes.len().min(SAMPLE_BYTES)];
    let body = sample.strip_prefix(b"<?xml")?;
    let end = body.windows(2).position(|pair| pair == b"?>")?;
    let mut declaration = std::str::from_utf8(&body[..end]).ok()?;
    if !matches!(attribute(&mut declaration, "version")?, "1.0" | "1.1") {
        return None;
    }
    let label = attribute(&mut declaration, "encoding")?;
    if !declaration.trim_matches(XML_SPACE).is_empty()
        && (!matches!(attribute(&mut declaration, "standalone")?, "yes" | "no")
            || !declaration.trim_matches(XML_SPACE).is_empty())
    {
        return None;
    }
    from_label(label.as_bytes())
}

pub(super) fn from_label(label: &[u8]) -> Option<Encoding> {
    let (page, _) = ALIASES.iter().find(|(_, names)| {
        names
            .split_ascii_whitespace()
            .any(|name| label.eq_ignore_ascii_case(name.as_bytes()))
    })?;
    Encoding::from_code_page(*page)
}

fn attribute<'a>(declaration: &mut &'a str, name: &str) -> Option<&'a str> {
    if !declaration.starts_with(XML_SPACE) {
        return None;
    }
    let value = declaration
        .trim_start_matches(XML_SPACE)
        .strip_prefix(name)?
        .trim_start_matches(XML_SPACE)
        .strip_prefix('=')?
        .trim_start_matches(XML_SPACE);
    let quote = value
        .chars()
        .next()
        .filter(|quote| matches!(quote, '\'' | '"'))?;
    let (value, remainder) = value[1..].split_once(quote)?;
    *declaration = remainder;
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_only_bounded_leading_xml_declarations() {
        let xml = Path::new("document.XML");
        let declared_windows = b"<?xml version='1.0' encoding='WiNdOwS-1251'?>\r\n<item/>";
        assert_eq!(
            declared(xml, declared_windows),
            Some(Encoding::CodePage(1251))
        );
        assert_eq!(
            declared(
                Path::new("vector.svg"),
                b"<?xml\nversion = \"1.1\"\tencoding='Shift_JIS' standalone=\"no\"?>"
            ),
            Some(Encoding::CodePage(932))
        );
        assert_eq!(declared(Path::new("document.txt"), declared_windows), None);
        for value in [
            &b" <?xml version='1.0' encoding='windows-1251'?>"[..],
            b"<?xml-stylesheet version='1.0' encoding='windows-1251'?>",
            b"<?xml encoding='windows-1251' version='1.0'?>",
            b"<?xml version='1.0'encoding='windows-1251'?>",
            b"<?xml version='1.0' encoding='windows-1251' encoding='UTF-8'?>",
            b"<?xml version='1.0' encoding='windows-1251' standalone='maybe'?>",
            b"<?xml version='1.0' encoding='windows-1251'",
            b"<?xml version='1.0' encoding='gb18030'?>",
            b"<?xml version='1.0' encoding='unsupported'?>",
        ] {
            assert_eq!(declared(xml, value), None, "{value:?}");
        }
        let too_long = format!(
            "<?xml{}version='1.0' encoding='windows-1251'?>",
            " ".repeat(SAMPLE_BYTES)
        );
        assert_eq!(declared(xml, too_long.as_bytes()), None);
    }
}
