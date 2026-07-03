//! Filename acceptance, sanitization, output-path building, and the
//! numeric-aware ("natural") ordering used to sort frames by filename.

use std::cmp::Ordering;
use std::path::Path;

const FALLBACK_NAME: &str = "index_sheet";

pub(crate) fn is_accepted(path: &Path) -> bool {
    match path.extension().and_then(|e| e.to_str()) {
        Some(ext) => {
            let ext = ext.to_ascii_lowercase();
            ext == "jpg" || ext == "jpeg" || ext == "png"
        }
        None => false,
    }
}

pub(crate) fn file_name_of(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string())
}

pub(crate) fn sanitize_file_name(name: &str) -> String {
    let trimmed = name.trim();
    let mut s: String = trimmed
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
                || (c as u32) < 0x20
            {
                '_'
            } else {
                c
            }
        })
        .collect();
    while s.ends_with('.') || s.ends_with(' ') {
        s.pop();
    }
    if s.is_empty() {
        FALLBACK_NAME.to_string()
    } else {
        s
    }
}

pub(crate) fn build_output_path(folder: &str, file_base: &str) -> String {
    let sep = if folder.contains('\\') { "\\" } else { "/" };
    format!("{folder}{sep}{}.jpg", sanitize_file_name(file_base))
}

fn trim_leading_zeros(digits: &[u8]) -> &[u8] {
    let mut i = 0;
    while i + 1 < digits.len() && digits[i] == b'0' {
        i += 1;
    }
    &digits[i..]
}

/// Compare filenames the way a file manager does: digit runs compare by numeric
/// value, everything else case-insensitively left to right.
pub(crate) fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let (mut i, mut j) = (0usize, 0usize);
    while i < a.len() && j < b.len() {
        if a[i].is_ascii_digit() && b[j].is_ascii_digit() {
            let start_a = i;
            while i < a.len() && a[i].is_ascii_digit() {
                i += 1;
            }
            let start_b = j;
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            let na = trim_leading_zeros(&a[start_a..i]);
            let nb = trim_leading_zeros(&b[start_b..j]);
            match na.len().cmp(&nb.len()).then_with(|| na.cmp(nb)) {
                Ordering::Equal => {}
                other => return other,
            }
        } else {
            match a[i].to_ascii_lowercase().cmp(&b[j].to_ascii_lowercase()) {
                Ordering::Equal => {
                    i += 1;
                    j += 1;
                }
                other => return other,
            }
        }
    }
    (a.len() - i).cmp(&(b.len() - j))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_supported_extensions() {
        assert!(is_accepted(Path::new("/x/a.JPG")));
        assert!(is_accepted(Path::new("/x/a.png")));
        assert!(!is_accepted(Path::new("/x/a.tiff")));
        assert!(!is_accepted(Path::new("/x/noext")));
    }

    #[test]
    fn sanitize_replaces_reserved_and_falls_back() {
        assert_eq!(sanitize_file_name("a<b>c/d"), "a_b_c_d");
        assert_eq!(sanitize_file_name("  name..  "), "name");
        assert_eq!(sanitize_file_name("   "), "index_sheet");
        assert_eq!(sanitize_file_name("holiday 2024"), "holiday 2024");
    }

    #[test]
    fn build_output_path_picks_separator() {
        assert_eq!(build_output_path("/a/b", "roll"), "/a/b/roll.jpg");
        assert_eq!(
            build_output_path("C:\\photos", "roll"),
            "C:\\photos\\roll.jpg"
        );
        assert_eq!(build_output_path("/a/b", "bad*name"), "/a/b/bad_name.jpg");
    }

    #[test]
    fn natural_cmp_is_numeric_aware() {
        assert_eq!(natural_cmp("img2.jpg", "img10.jpg"), Ordering::Less);
        assert_eq!(natural_cmp("img10.jpg", "img2.jpg"), Ordering::Greater);
        assert_eq!(natural_cmp("IMG_001.jpg", "img_001.jpg"), Ordering::Equal);
        assert_eq!(natural_cmp("a.jpg", "b.jpg"), Ordering::Less);
    }
}
