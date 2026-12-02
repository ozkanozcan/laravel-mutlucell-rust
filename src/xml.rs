//! A tiny XML request builder on top of `quick-xml`.
//!
//! Every text and attribute value goes through the writer's escaping, so user text can never
//! change the structure of a request. Characters that XML 1.0 cannot represent at all (most
//! control characters) are dropped first, because escaping cannot express them.

use quick_xml::Writer;
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, BytesText, Event};

use crate::error::{Error, Result};

/// A child element: either text or a group of children.
pub(crate) enum Node {
    Text(&'static str, String),
    Group(&'static str, Vec<Node>),
}

/// Whether XML 1.0 allows the character.
fn is_xml_char(character: char) -> bool {
    matches!(character,
        '\t' | '\n' | '\r'
        | '\u{20}'..='\u{D7FF}'
        | '\u{E000}'..='\u{FFFD}'
        | '\u{10000}'..='\u{10FFFF}')
}

fn clean(value: &str) -> String {
    value.chars().filter(|character| is_xml_char(*character)).collect()
}

fn failure(error: impl std::fmt::Display) -> Error {
    Error::Config(format!("could not build the XML request: {error}"))
}

fn write_node(writer: &mut Writer<Vec<u8>>, node: &Node) -> Result<()> {
    match node {
        Node::Text(name, value) => {
            writer
                .write_event(Event::Start(BytesStart::new(*name)))
                .map_err(failure)?;
            writer
                .write_event(Event::Text(BytesText::new(&clean(value))))
                .map_err(failure)?;
            writer.write_event(Event::End(BytesEnd::new(*name))).map_err(failure)?;
        }
        Node::Group(name, children) => {
            writer
                .write_event(Event::Start(BytesStart::new(*name)))
                .map_err(failure)?;

            for child in children {
                write_node(writer, child)?;
            }

            writer.write_event(Event::End(BytesEnd::new(*name))).map_err(failure)?;
        }
    }

    Ok(())
}

/// Render `<?xml ...?><root attr="..">children</root>` (a self-closing root without children).
pub(crate) fn document(root: &'static str, attributes: &[(&'static str, String)], children: &[Node]) -> Result<String> {
    let mut writer = Writer::new(Vec::new());

    writer
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))
        .map_err(failure)?;

    let mut start = BytesStart::new(root);

    for (name, value) in attributes {
        start.push_attribute((*name, clean(value).as_str()));
    }

    if children.is_empty() {
        writer.write_event(Event::Empty(start)).map_err(failure)?;
    } else {
        writer.write_event(Event::Start(start)).map_err(failure)?;

        for child in children {
            write_node(&mut writer, child)?;
        }

        writer.write_event(Event::End(BytesEnd::new(root))).map_err(failure)?;
    }

    String::from_utf8(writer.into_inner()).map_err(failure)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_in_text_and_attributes_is_escaped() {
        let xml = document(
            "smspack",
            &[("ka", "a\"b<c&d".to_owned())],
            &[Node::Group(
                "mesaj",
                vec![Node::Text("metin", "</metin><x a='1'>&amp; \"q\"".to_owned())],
            )],
        )
        .unwrap_or_default();

        assert!(xml.contains(r#"ka="a&quot;b&lt;c&amp;d""#), "{xml}");
        assert!(
            xml.contains("<metin>&lt;/metin&gt;&lt;x a=&apos;1&apos;&gt;&amp;amp; &quot;q&quot;</metin>"),
            "{xml}"
        );
        assert!(!xml.contains("<x "), "{xml}");
    }

    #[test]
    fn unrepresentable_control_characters_are_dropped() {
        let xml = document("a", &[], &[Node::Text("b", "x\u{0}\u{8}y\tz\nü".to_owned())]).unwrap_or_default();

        assert!(xml.contains("<b>xy\tz\nü</b>"), "{xml}");
    }

    #[test]
    fn a_root_without_children_is_self_closing() {
        let xml = document("smskredi", &[("ka", "u".to_owned())], &[]).unwrap_or_default();

        assert_eq!(xml, r#"<?xml version="1.0" encoding="UTF-8"?><smskredi ka="u"/>"#);
    }
}
