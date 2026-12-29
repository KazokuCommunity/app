//! Mengubah penjelasan mod (Markdown Modrinth atau HTML CurseForge) menjadi blok sederhana
//! yang bisa digambar launcher. Skrip, gaya, dan bingkai tertanam diabaikan.
use std::ops::Range;

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Heading(u8, Text),
    Paragraph(Text),
    Item(u8, Text),
    Code(String),
    Image { url: String, link: Option<String> },
    Rule,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Text {
    pub text: String,
    pub spans: Vec<(Range<usize>, Look)>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub link: Option<String>,
}

/// Batas supaya halaman raksasa tidak membuat launcher tersendat.
const BLOCKS: usize = 400;

pub fn markdown(source: &str) -> Vec<Block> {
    use pulldown_cmark::{Options, Parser, html};
    let mut out = String::with_capacity(source.len() * 2);
    html::push_html(
        &mut out,
        Parser::new_ext(
            source,
            Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TABLES,
        ),
    );
    html_blocks(&out)
}

fn entity(name: &str) -> Option<char> {
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        "copy" => '©',
        "reg" => '®',
        "trade" => '™',
        "hellip" => '…',
        "mdash" => '—',
        "ndash" => '–',
        "bull" => '•',
        "rsquo" => '’',
        "lsquo" => '‘',
        "ldquo" => '“',
        "rdquo" => '”',
        "times" => '×',
        "rarr" => '→',
        _ => {
            let code = name.strip_prefix('#')?;
            let number = match code.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => code.parse().ok()?,
            };
            return char::from_u32(number).filter(|c| !c.is_control());
        }
    })
}
fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest[1..].find([';', '&', ' ', '<']).map(|i| i + 1);
        match end {
            Some(end) if rest.as_bytes()[end] == b';' && entity(&rest[1..end]).is_some() => {
                out.extend(entity(&rest[1..end]));
                rest = &rest[end + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

struct Tag {
    name: String,
    closing: bool,
    attributes: Vec<(String, String)>,
}
impl Tag {
    fn parse(source: &str) -> Self {
        let closing = source.starts_with('/');
        let source = source.trim_start_matches('/');
        let end = source
            .find(|c: char| c.is_whitespace() || c == '/')
            .unwrap_or(source.len());
        let mut attributes = Vec::new();
        let mut rest = source[end..].trim_start();
        while let Some(at) = rest.find('=') {
            let name = rest[..at].split_whitespace().last().unwrap_or("");
            let value = rest[at + 1..].trim_start();
            let (value, next) = match value.chars().next() {
                Some(quote @ ('"' | '\'')) => {
                    let end = value[1..].find(quote).map_or(value.len(), |i| i + 1);
                    (&value[1..end], value.get(end + 1..).unwrap_or(""))
                }
                _ => {
                    let end = value.find(char::is_whitespace).unwrap_or(value.len());
                    (&value[..end], &value[end..])
                }
            };
            attributes.push((name.to_ascii_lowercase(), unescape(value)));
            rest = next.trim_start();
        }
        Self {
            name: source[..end].to_ascii_lowercase(),
            closing,
            attributes,
        }
    }
    fn get(&self, name: &str) -> Option<String> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.trim().to_owned())
    }
}

/// Akhir tag, dengan memperhitungkan tanda > di dalam kutip.
fn tag_end(source: &str) -> Option<usize> {
    let mut quote = None;
    for (at, c) in source.char_indices() {
        match (quote, c) {
            (None, '>') => return Some(at),
            (None, '"' | '\'') => quote = Some(c),
            (Some(open), c) if c == open => quote = None,
            _ => {}
        }
    }
    None
}

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Heading(u8),
    Paragraph,
    Item(u8),
}

#[derive(Default)]
struct Builder {
    blocks: Vec<Block>,
    text: Text,
    look: Look,
    shape: Option<Shape>,
}
impl Builder {
    fn push(&mut self, text: &str) {
        for part in text.split_inclusive(char::is_whitespace) {
            let word = part.trim_end();
            let gap = part.len() > word.len();
            if !word.is_empty() {
                let from = self.text.text.len();
                self.text.text.push_str(word);
                if self.look != Look::default() {
                    let to = self.text.text.len();
                    match self.text.spans.last_mut() {
                        Some((range, look))
                            if *look == self.look
                                && self.text.text[range.end..from].trim().is_empty() =>
                        {
                            range.end = to
                        }
                        _ => self.text.spans.push((from..to, self.look.clone())),
                    }
                }
            }
            if gap && !self.text.text.is_empty() && !self.text.text.ends_with([' ', '\n']) {
                self.text.text.push(' ');
            }
        }
    }
    fn finish(&mut self) {
        let mut text = std::mem::take(&mut self.text);
        text.text.truncate(text.text.trim_end().len());
        let length = text.text.len();
        text.spans.retain(|(range, _)| range.end <= length);
        if text.text.is_empty() || self.blocks.len() >= BLOCKS {
            return;
        }
        self.blocks
            .push(match self.shape.unwrap_or(Shape::Paragraph) {
                Shape::Heading(level) => Block::Heading(level, text),
                Shape::Paragraph => Block::Paragraph(text),
                Shape::Item(depth) => Block::Item(depth, text),
            });
    }
}

fn web(url: Option<String>) -> Option<String> {
    let url = url?;
    // CurseForge membungkus tautan keluar di halamannya sendiri.
    let url = match url.split_once("linkout?remoteUrl=") {
        Some((_, target)) => {
            let once = percent(target);
            percent(&once)
        }
        None => url,
    };
    let url = match url.strip_prefix("//") {
        Some(rest) => format!("https://{rest}"),
        None => url,
    };
    url.starts_with("https://").then_some(url)
}
fn percent(text: &str) -> String {
    url::form_urlencoded::parse(format!("a={}", text.replace('+', "%2B")).as_bytes())
        .next()
        .map(|(_, value)| value.into_owned())
        .unwrap_or_default()
}

pub fn html_blocks(source: &str) -> Vec<Block> {
    let mut out = Builder::default();
    let mut rest = source;
    let mut depth = 0u8;
    while !rest.is_empty() {
        let Some(at) = rest.find('<') else {
            out.push(&unescape(rest));
            break;
        };
        out.push(&unescape(&rest[..at]));
        rest = &rest[at + 1..];
        if let Some(after) = rest.strip_prefix("!--") {
            rest = after.find("-->").map_or("", |end| &after[end + 3..]);
            continue;
        }
        if !rest.starts_with(|c: char| c.is_ascii_alphabetic() || c == '/' || c == '!') {
            out.push("<");
            continue;
        }
        let Some(end) = tag_end(rest) else { break };
        let tag = Tag::parse(&rest[..end]);
        rest = &rest[end + 1..];
        let open = !tag.closing;
        match tag.name.as_str() {
            "script" | "style" | "iframe" | "svg" | "noscript" | "video" | "head" if open => {
                let close = format!("</{}", tag.name);
                let lower = rest.to_ascii_lowercase();
                if let Some(at) = lower.find(&close) {
                    rest = rest[at..].find('>').map_or("", |end| &rest[at + end + 1..]);
                }
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                out.finish();
                let level = tag.name.as_bytes()[1] - b'0';
                out.shape = open.then_some(Shape::Heading(level));
            }
            "p" | "div" | "center" | "blockquote" | "section" | "table" | "tr" | "details"
            | "summary" | "article" | "figure" => {
                // Paragraf di dalam butir daftar tetap bagian dari butir itu.
                if !matches!(out.shape, Some(Shape::Item(_))) || !out.text.text.is_empty() {
                    out.finish();
                }
                if !matches!(out.shape, Some(Shape::Item(_))) {
                    out.shape = None;
                }
            }
            "td" | "th" if tag.closing && !out.text.text.is_empty() => out.push("  "),
            "br" => {
                if !out.text.text.is_empty() {
                    out.text.text.truncate(out.text.text.trim_end().len());
                    out.text.text.push('\n');
                }
            }
            "ul" | "ol" => {
                out.finish();
                depth = if open {
                    depth.saturating_add(1)
                } else {
                    depth.saturating_sub(1)
                };
                out.shape = None;
            }
            "li" => {
                out.finish();
                out.shape = open.then_some(Shape::Item(depth.max(1)));
            }
            "hr" => {
                out.finish();
                if out.blocks.last() != Some(&Block::Rule) && out.blocks.len() < BLOCKS {
                    out.blocks.push(Block::Rule);
                }
            }
            "b" | "strong" => out.look.bold = open,
            "i" | "em" => out.look.italic = open,
            "a" => out.look.link = if open { web(tag.get("href")) } else { None },
            "code" => out.look.code = open,
            "pre" if open => {
                out.finish();
                let end = rest.find("</pre>").unwrap_or(rest.len());
                let mut code = String::new();
                let mut inner = &rest[..end];
                while let Some(at) = inner.find('<') {
                    code.push_str(&inner[..at]);
                    inner = inner[at..].find('>').map_or("", |e| &inner[at + e + 1..]);
                }
                code.push_str(inner);
                let code = unescape(&code).trim_matches('\n').to_owned();
                if !code.trim().is_empty() && out.blocks.len() < BLOCKS {
                    out.blocks.push(Block::Code(code));
                }
                rest = rest[end..].strip_prefix("</pre>").unwrap_or("");
            }
            "img" => {
                if let Some(url) = web(tag.get("src")).filter(|_| out.blocks.len() < BLOCKS) {
                    let shape = out.shape;
                    out.finish();
                    out.shape = shape;
                    out.blocks.push(Block::Image {
                        url,
                        link: out.look.link.clone(),
                    });
                }
            }
            _ => {}
        }
    }
    out.finish();
    out.blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(text: &Text) -> &str {
        &text.text
    }

    #[test]
    fn markdown_modrinth_dibaca() {
        let blocks = markdown(
            "# Jade\n\nMenampilkan **info blok** dan [tautan](https://jade.example).\n\n- satu\n- dua\n  - dalam\n\n```\nkode <x>\n```\n\n![a](https://cdn.modrinth.com/a.png)\n\n---\n<center>Tengah &amp; rapi</center>",
        );
        assert!(matches!(&blocks[0], Block::Heading(1, t) if plain(t) == "Jade"));
        let Block::Paragraph(text) = &blocks[1] else {
            panic!("{blocks:?}")
        };
        assert_eq!(text.text, "Menampilkan info blok dan tautan.");
        assert!(text.spans[0].1.bold && &text.text[text.spans[0].0.clone()] == "info blok");
        assert_eq!(
            text.spans[1].1.link.as_deref(),
            Some("https://jade.example")
        );
        let items: Vec<_> = blocks
            .iter()
            .filter_map(|b| match b {
                Block::Item(depth, t) => Some((*depth, plain(t))),
                _ => None,
            })
            .collect();
        assert_eq!(items, [(1, "satu"), (1, "dua"), (2, "dalam")]);
        assert!(blocks.contains(&Block::Code("kode <x>".into())));
        assert!(blocks.contains(&Block::Rule));
        assert!(
            blocks
                .iter()
                .any(|b| matches!(b, Block::Image { url, .. } if url.ends_with("a.png")))
        );
        assert!(matches!(blocks.last(), Some(Block::Paragraph(t)) if plain(t) == "Tengah & rapi"));
    }

    #[test]
    fn html_curseforge_dibersihkan() {
        let blocks = html_blocks(
            r#"<script>alert(1)</script><p>Halo<br>dunia <a href="/linkout?remoteUrl=https%253a%252f%252fgithub.com%252fx">kode</a></p><p><img src="https://media.forgecdn.net/a.png" onerror="x>y"></p><iframe src="https://x"></iframe><a href="javascript:alert(1)">klik</a><style>p{}</style>"#,
        );
        let Block::Paragraph(text) = &blocks[0] else {
            panic!("{blocks:?}")
        };
        assert_eq!(text.text, "Halo\ndunia kode");
        assert_eq!(
            text.spans[0].1.link.as_deref(),
            Some("https://github.com/x")
        );
        assert!(matches!(&blocks[1], Block::Image { .. }));
        assert!(
            matches!(&blocks[2], Block::Paragraph(t) if t.text == "klik" && t.spans.is_empty())
        );
        assert_eq!(blocks.len(), 3);
    }

    #[test]
    fn halaman_rusak_tidak_membuat_macet() {
        for bad in [
            "<",
            "<p",
            "a < b",
            "&",
            "&#xZZ;",
            "<a href=",
            "<img src='x",
            "</",
            "<!--",
            "<pre>x",
            "&#0;",
            "é<b>ü",
            "<p>é&é;",
        ] {
            html_blocks(bad);
            markdown(bad);
        }
        assert!(html_blocks(&"<p>x</p>".repeat(5000)).len() <= BLOCKS);
    }
}
