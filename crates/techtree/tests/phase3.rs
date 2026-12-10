//! Phase 3 checks: the offline HTML page and the text view.

mod common;

use common::*;
use stellaris_techtree::{html, text, State};

fn embedded_json(page: &str) -> serde_json::Value {
    let start_tag = r#"<script id="tree-data" type="application/json">"#;
    let i = page.find(start_tag).expect("data script") + start_tag.len();
    let j = i + page[i..].find("</script>").expect("end of data script");
    serde_json::from_str(&page[i..j]).expect("embedded data is valid JSON")
}

#[test]
fn page_is_self_contained_and_carries_all_techs() {
    let Some(t) = mid_tree() else { return };
    let page = html::render(t);
    assert!(page.starts_with("<!DOCTYPE html>"));
    assert!(
        !page.contains("__DATA__") && !page.contains("__TITLE__") && !page.contains("__ICONS__")
    );
    // tech icons: one embedded JPEG sheet, every tech has a tile in it
    assert!(page.contains("background-image:url(data:image/jpeg;base64,/9j/"));
    assert!(page.contains("<title>Commonwealth of Man (2264.06.07) - Tech tree</title>"));
    // offline: nothing loaded from the network
    for bad in ["src=\"http", "href=\"http", "@import", "url(http", "<link "] {
        assert!(!page.contains(bad), "page references the network: {bad}");
    }
    let d = embedded_json(&page);
    assert_eq!(d["techs"].as_array().unwrap().len(), t.techs.len());
    assert_eq!(d["has_save"], true);
    assert_eq!(d["counts"]["researching"], 3);
    let cf = d["techs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["key"] == "tech_cold_fusion_power")
        .unwrap();
    assert_eq!(cf["state"], "researching");
    assert_eq!(cf["name"], "Cold Fusion Power");
    assert_eq!(cf["prerequisites"][0], "tech_fusion_power");
    let sheet = &d["icon_sheet"];
    assert_eq!(sheet["size"], 52);
    let tiles = sheet["cols"].as_u64().unwrap() * sheet["rows"].as_u64().unwrap();
    for x in d["techs"].as_array().unwrap() {
        let i = x["icon"]
            .as_u64()
            .unwrap_or_else(|| panic!("{} has no icon", x["key"]));
        assert!(i < tiles);
    }
    // the image travels as CSS, not inside the JSON
    assert!(d.get("icon_jpeg").is_none());
    // every state the page colours is a known one
    for x in d["techs"].as_array().unwrap() {
        let s = x["state"].as_str().unwrap();
        assert!(
            [
                "researched",
                "researching",
                "option",
                "available",
                "locked",
                "maybe_unavailable"
            ]
            .contains(&s),
            "{s}"
        );
    }
    // the page's labels and the required weight note
    for needle in [
        "Hide researched",
        "What's next",
        "base weight from game files, actual draw chance depends on modifiers",
        "May not be available",
        "Show unavailable",
        "Stand-alone techs",
        "Lines lead from a tech to what it unlocks",
    ] {
        assert!(page.contains(needle), "missing {needle}");
    }
    // the web UI opens techs through this hook, and hides the page header with ?embed
    assert!(page.contains("window.selectTech") && page.contains("embed"));
    // the save has no real cost after modifiers, so the page shows no progress percentage
    assert!(!page.contains("progress / t.cost") && !page.contains("progressOf"));
}

#[test]
fn script_breaking_text_is_escaped() {
    let Some(t) = mid_tree() else { return };
    let mut t = t.clone();
    let nasty = "</script><script>alert(1)</script><!-- & \"quotes\" \u{2028}";
    t.techs[0].description = Some(nasty.to_string());
    t.empire = Some("<b>Evil & Co</b>".into());
    let page = html::render(&t);
    assert_eq!(page.matches("<script>alert(1)").count(), 0);
    assert!(page.contains("<title>&lt;b&gt;Evil &amp; Co&lt;/b&gt;"));
    let d = embedded_json(&page);
    assert_eq!(d["techs"][0]["description"], nasty);
}

#[test]
fn page_without_a_save() {
    let Some(g) = game() else { return };
    let t = stellaris_techtree::analyse(None, g, &stellaris_core::config::DlcConfig::default());
    let page = html::render(&t);
    let d = embedded_json(&page);
    assert_eq!(d["has_save"], false);
    assert!(page.contains("<title>Stellaris tech tree</title>"));
    assert!(t.techs.iter().all(|x| x.state != State::Researched));
}

#[test]
fn text_view_whats_next_snapshot() {
    let Some(t) = mid_tree() else { return };
    let full = text::render(t, true);
    let next = &full[..full.find("=== Physics ===").unwrap()];
    insta::assert_snapshot!("techtree_text_whats_next_mid", next);
    // researched techs are counted, not listed, with hide_researched
    assert!(full.contains("[x] 9 researched (hidden)"));
    assert!(!text::render(t, false).contains("researched (hidden)"));
    // every non-repeatable tech appears in the tier lists of the full view
    let all = text::render(t, false);
    for x in t.techs.iter().filter(|x| !x.is_repeatable) {
        assert!(all.contains(&x.name), "{} missing from text view", x.key);
    }
}
