//! Self-contained offline tech tree page: one HTML file with the data,
//! styles and script inline (no network access needed).

use crate::analysis::TechTree;

const TEMPLATE: &str = include_str!("../assets/techtree.html");

fn esc_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// JSON that is safe inside `<script type="application/json">`.
fn script_json(tree: &TechTree) -> String {
    let json = serde_json::to_string(tree).expect("tech tree serialises");
    // Every "<" as a JSON unicode escape (same string once parsed), so nothing in the data
    // can end or alter the script element.
    let bs = char::from(92u8);
    json.replace('<', &format!("{bs}u003c"))
}

/// Standard base64 (for the icon sheet's data URL).
fn base64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                out.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// CSS value for the icon sheet: an embedded JPEG, or `none`.
fn icons_css(tree: &TechTree) -> String {
    if tree.icon_jpeg.is_empty() {
        "none".into()
    } else {
        format!("url(data:image/jpeg;base64,{})", base64(&tree.icon_jpeg))
    }
}

pub fn render(tree: &TechTree) -> String {
    let title = match (&tree.empire, &tree.date) {
        (Some(e), Some(d)) => format!("{e} ({d}) - Tech tree"),
        (Some(e), None) => format!("{e} - Tech tree"),
        _ => "Stellaris tech tree".to_string(),
    };
    // __DATA__ last: the data itself may contain the other placeholder text.
    TEMPLATE
        .replacen("__TITLE__", &esc_html(&title), 1)
        .replacen("__ICONS__", &icons_css(tree), 1)
        .replacen("__DATA__", &script_json(tree), 1)
}

#[cfg(test)]
mod tests {
    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(super::base64(b""), "");
        assert_eq!(super::base64(b"f"), "Zg==");
        assert_eq!(super::base64(b"fo"), "Zm8=");
        assert_eq!(super::base64(b"foo"), "Zm9v");
        assert_eq!(super::base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(super::base64(&[0xff, 0xd8, 0xff]), "/9j/");
    }

    #[test]
    fn template_has_placeholders_once() {
        assert_eq!(super::TEMPLATE.matches("__TITLE__").count(), 1);
        assert_eq!(super::TEMPLATE.matches("__DATA__").count(), 1);
        assert_eq!(super::TEMPLATE.matches("__ICONS__").count(), 1);
        assert!(
            !super::TEMPLATE.contains("http://") && !super::TEMPLATE.contains("https://"),
            "page must work offline"
        );
    }
}
