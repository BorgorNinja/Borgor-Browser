//! Pure-Rust WebFont (WOFF2, WOFF1, OpenType/TrueType) decoder and `@font-face`
//! registration layer for BorgorEngine, modeled on Firefox's `gfxUserFontSet`
//! and Chrome's `FontFaceSet`.

use std::fmt;

use fontique::{Collection, FontInfoOverride, FontStyle, FontWeight};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontFormat {
    Woff2,
    Woff1,
    TrueType,
    OpenType,
    TrueTypeCollection,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FontDecodeError {
    EmptyInput,
    UnsupportedFormat,
    DecompressionFailed(String),
}

impl fmt::Display for FontDecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "empty font payload"),
            Self::UnsupportedFormat => write!(f, "unsupported font format"),
            Self::DecompressionFailed(msg) => write!(f, "webfont decompression failed: {msg}"),
        }
    }
}

impl std::error::Error for FontDecodeError {}

#[derive(Debug, Clone)]
pub struct DecodedWebFont {
    pub sfnt_bytes: Vec<u8>,
    pub source_format: FontFormat,
}

#[derive(Debug, Clone, Default)]
pub struct WebFontDescriptor {
    pub family: Option<String>,
    pub weight: Option<f32>,
    pub italic: Option<bool>,
}

/// Detect the container format of raw font bytes from their 4-byte signature.
pub fn detect_format(bytes: &[u8]) -> FontFormat {
    if bytes.len() < 4 {
        return FontFormat::Unknown;
    }
    match &bytes[0..4] {
        b"wOF2" => FontFormat::Woff2,
        b"wOFF" => FontFormat::Woff1,
        b"OTTO" => FontFormat::OpenType,
        b"ttcf" => FontFormat::TrueTypeCollection,
        [0x00, 0x01, 0x00, 0x00] | b"true" | b"typ1" => FontFormat::TrueType,
        _ => FontFormat::Unknown,
    }
}

/// Decode WOFF2/WOFF1 web fonts into raw OpenType/TrueType SFNT bytes, or pass
/// raw SFNT/TTC font data straight through.
pub fn decode_webfont(bytes: &[u8]) -> Result<DecodedWebFont, FontDecodeError> {
    if bytes.is_empty() {
        return Err(FontDecodeError::EmptyInput);
    }
    let format = detect_format(bytes);
    match format {
        FontFormat::Woff2 => wuff::decompress_woff2(bytes)
            .map(|sfnt_bytes| DecodedWebFont {
                sfnt_bytes,
                source_format: FontFormat::Woff2,
            })
            .map_err(|e| FontDecodeError::DecompressionFailed(format!("{e:?}"))),
        FontFormat::Woff1 => wuff::decompress_woff1(bytes)
            .map(|sfnt_bytes| DecodedWebFont {
                sfnt_bytes,
                source_format: FontFormat::Woff1,
            })
            .map_err(|e| FontDecodeError::DecompressionFailed(format!("{e:?}"))),
        FontFormat::TrueType | FontFormat::OpenType | FontFormat::TrueTypeCollection => {
            Ok(DecodedWebFont {
                sfnt_bytes: bytes.to_vec(),
                source_format: format,
            })
        }
        FontFormat::Unknown => Err(FontDecodeError::UnsupportedFormat),
    }
}

/// Decode and register a downloaded web font into a `fontique::Collection`,
/// applying CSS `@font-face` family/weight/style overrides when provided.
pub fn register_webfont_into_collection(
    collection: &mut Collection,
    bytes: &[u8],
    desc: Option<&WebFontDescriptor>,
) -> bool {
    let Ok(decoded) = decode_webfont(bytes) else {
        return false;
    };
    let family_override = desc
        .and_then(|d| d.family.as_deref())
        .map(|s| s.trim().trim_matches(|c| c == '"' || c == '\''))
        .filter(|s| !s.is_empty());
    let weight_override = desc
        .and_then(|d| d.weight)
        .filter(|w| w.is_finite() && *w > 0.0)
        .map(|w| FontWeight::new(w.clamp(1.0, 1000.0)));
    let style_override = desc.and_then(|d| d.italic).map(|it| {
        if it {
            FontStyle::Italic
        } else {
            FontStyle::Normal
        }
    });

    let info_override = if family_override.is_some()
        || weight_override.is_some()
        || style_override.is_some()
    {
        Some(FontInfoOverride {
            family_name: family_override,
            weight: weight_override,
            style: style_override,
            ..Default::default()
        })
    } else {
        None
    };

    let registered = collection.register_fonts(decoded.sfnt_bytes.into(), info_override);
    !registered.is_empty()
}

/// Build a CSS comma-separated `font-family` stack string suitable for Parley's
/// `FontFamily::Source`, normalizing quotes and ensuring a generic fallback.
pub fn format_css_font_stack(families: &[String]) -> Option<String> {
    if families.is_empty() {
        return None;
    }
    let mut parts = Vec::with_capacity(families.len() + 1);
    let mut has_generic = false;
    for raw in families {
        let cleaned = raw.trim().trim_matches(|c| c == '"' || c == '\'').trim();
        if cleaned.is_empty() {
            continue;
        }
        let lower = cleaned.to_ascii_lowercase();
        match lower.as_str() {
            "serif" | "sans-serif" | "monospace" | "cursive" | "fantasy" | "system-ui"
            | "ui-serif" | "ui-sans-serif" | "ui-monospace" | "ui-rounded" | "emoji"
            | "math" | "fangsong" => {
                has_generic = true;
                let mapped = match lower.as_str() {
                    "ui-sans-serif" | "-apple-system" | "blinkmacsystemfont" => "sans-serif",
                    "ui-serif" => "serif",
                    "ui-monospace" => "monospace",
                    "ui-rounded" => "sans-serif",
                    _ => lower.as_str(),
                };
                parts.push(mapped.to_string());
            }
            "-apple-system" | "blinkmacsystemfont" => {
                has_generic = true;
                parts.push("sans-serif".to_string());
            }
            _ => {
                if cleaned.contains(' ') || cleaned.contains(',') {
                    parts.push(format!("\"{}\"", cleaned.replace('"', "")));
                } else {
                    parts.push(cleaned.to_string());
                }
            }
        }
    }
    if parts.is_empty() {
        return None;
    }
    if !has_generic {
        parts.push("sans-serif".to_string());
    }
    Some(parts.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_font_formats_and_formats_font_stacks() {
        assert_eq!(detect_format(b"wOF2xxxx"), FontFormat::Woff2);
        assert_eq!(detect_format(b"wOFFxxxx"), FontFormat::Woff1);
        assert_eq!(detect_format(b"OTTOxxxx"), FontFormat::OpenType);
        assert_eq!(detect_format(&[0x00, 0x01, 0x00, 0x00]), FontFormat::TrueType);
        assert_eq!(detect_format(b"ttcfxxxx"), FontFormat::TrueTypeCollection);
        assert_eq!(detect_format(b"<html>"), FontFormat::Unknown);

        assert!(decode_webfont(b"").is_err());
        assert!(decode_webfont(b"<html>not a font</html>").is_err());

        let stack = format_css_font_stack(&[
            "\"Alfa Slab One\"".to_string(),
            "serif".to_string(),
        ])
        .unwrap();
        assert_eq!(stack, "\"Alfa Slab One\", serif");

        let stack2 = format_css_font_stack(&["Roboto".to_string()]).unwrap();
        assert_eq!(stack2, "Roboto, sans-serif");
    }
}
