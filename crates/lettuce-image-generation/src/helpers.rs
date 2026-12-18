//! Small pure helpers shared by remote image providers, storage and backups.

use std::collections::HashSet;

const MAX_KEYWORDS: usize = 32;
const MAX_KEYWORD_BYTES: usize = 160;

/// Trimmed keywords of at most 160 bytes, deduplicated ignoring case, at
/// most 32.
#[must_use]
pub fn normalize_lora_keywords(values: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut keywords = Vec::new();
    for value in values {
        let value = value.trim();
        if value.is_empty() || value.len() > MAX_KEYWORD_BYTES {
            continue;
        }
        if seen.insert(value.to_lowercase()) {
            keywords.push(value.to_owned());
        }
        if keywords.len() == MAX_KEYWORDS {
            break;
        }
    }
    keywords
}

/// A positive `WxH`, else the defaults.
#[must_use]
pub fn parse_size_dimensions(
    size: Option<&str>,
    default_width: u32,
    default_height: u32,
) -> (u32, u32) {
    let Some((width, height)) = size.and_then(|size| size.split_once('x')) else {
        return (default_width, default_height);
    };
    let width = width.parse::<u32>().ok().filter(|value| *value > 0);
    let height = height.parse::<u32>().ok().filter(|value| *value > 0);
    match (width, height) {
        (Some(width), Some(height)) => (width, height),
        _ => (default_width, default_height),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keywords_are_trimmed_deduplicated_and_bounded() {
        let values = [
            String::new(),
            "  ".to_owned(),
            " x ".to_owned(),
            "A".repeat(161),
            "Trigger".to_owned(),
            "trigger".to_owned(),
            " Style ".to_owned(),
        ];
        assert_eq!(
            normalize_lora_keywords(values),
            ["x", "Trigger", "Style"]
        );
        let many = (0..40).map(|index| format!("k{index}"));
        assert_eq!(normalize_lora_keywords(many).len(), MAX_KEYWORDS);
    }

    #[test]
    fn sizes_fall_back_to_defaults() {
        assert_eq!(parse_size_dimensions(Some("512x768"), 1, 2), (512, 768));
        assert_eq!(parse_size_dimensions(Some("0x768"), 1, 2), (1, 2));
        assert_eq!(parse_size_dimensions(Some("bad"), 1, 2), (1, 2));
        assert_eq!(parse_size_dimensions(None, 1, 2), (1, 2));
    }
}
