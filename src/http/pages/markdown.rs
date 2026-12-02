//! `<x-markdown>` as the `*_html` props carry it: CommonMark with raw HTML escaped and soft line
//! breaks kept visible.

use pulldown_cmark::{CowStr, Event, Options, Parser, Tag, html};

/// The schemes a rendered link or image may point to; anything else, `javascript:` above all,
/// becomes an empty target.
const SAFE_SCHEMES: [&str; 4] = ["http:", "https:", "mailto:", "nostr:"];

pub fn to_html(markdown: &str) -> String {
    let events =
        Parser::new_ext(markdown, Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TABLES).map(|event| match event {
            Event::Html(raw) | Event::InlineHtml(raw) => Event::Text(raw),
            Event::SoftBreak => Event::HardBreak,
            Event::Start(Tag::Link {
                link_type,
                dest_url,
                title,
                id,
            }) => Event::Start(Tag::Link {
                link_type,
                dest_url: safe(dest_url),
                title,
                id,
            }),
            Event::Start(Tag::Image {
                link_type,
                dest_url,
                title,
                id,
            }) => Event::Start(Tag::Image {
                link_type,
                dest_url: safe(dest_url),
                title,
                id,
            }),
            event => event,
        });

    let mut output = String::new();
    html::push_html(&mut output, events);
    output
}

/// The markdown of a nullable text column; nothing to render is `None`.
pub fn optional(markdown: Option<&str>) -> Option<String> {
    markdown.filter(|markdown| !markdown.trim().is_empty()).map(to_html)
}

/// A relative target stays; an absolute one needs a scheme from the allow list.
fn safe(url: CowStr<'_>) -> CowStr<'_> {
    let lower = url.trim_start().to_ascii_lowercase();
    let scheme_end = lower.find([':', '/', '?', '#']);
    let has_scheme = scheme_end.is_some_and(|end| lower.as_bytes()[end] == b':');

    if !has_scheme || SAFE_SCHEMES.iter().any(|scheme| lower.starts_with(scheme)) {
        url
    } else {
        CowStr::Borrowed("")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_html_is_escaped() {
        assert_eq!(to_html("<script>x</script>"), "&lt;script&gt;x&lt;/script&gt;");
        assert_eq!(to_html("a <b>b</b>"), "<p>a &lt;b&gt;b&lt;/b&gt;</p>\n");
    }

    #[test]
    fn a_single_line_break_stays_visible() {
        assert_eq!(to_html("one\ntwo"), "<p>one<br />\ntwo</p>\n");
    }

    #[test]
    fn a_script_link_loses_its_target() {
        assert_eq!(to_html("[x](javascript:alert(1))"), "<p><a href=\"\">x</a></p>\n");
        assert_eq!(to_html("[x](https://a.b)"), "<p><a href=\"https://a.b\">x</a></p>\n");
        assert_eq!(to_html("[x](/de/meetups)"), "<p><a href=\"/de/meetups\">x</a></p>\n");
    }
}
