//! Menggambar penjelasan mod dan dokumen dari blok sederhana.
use super::*;
use crate::markup::{Block, Text};
use gpui::{HighlightStyle, InteractiveText, StyledText, UnderlineStyle};

fn rich(id: ElementId, text: &Text) -> AnyElement {
    let mut links = Vec::new();
    let mut targets = Vec::new();
    let highlights: Vec<_> = text
        .spans
        .iter()
        .map(|(range, look)| {
            let mut style = HighlightStyle::default();
            if look.bold {
                style.font_weight = Some(FontWeight::BOLD);
                style.color = Some(rgb(palette().text).into());
            }
            if look.italic {
                style.font_style = Some(gpui::FontStyle::Italic);
            }
            if look.code {
                style.background_color = Some(rgb(palette().raised).into());
                style.color = Some(rgb(palette().accent_hover).into());
            }
            if let Some(url) = &look.link {
                style.color = Some(rgb(palette().accent_hover).into());
                style.underline = Some(UnderlineStyle {
                    thickness: px(1.),
                    ..Default::default()
                });
                links.push(range.clone());
                targets.push(url.clone());
            }
            (range.clone(), style)
        })
        .collect();
    let styled = StyledText::new(text.text.clone()).with_highlights(highlights);
    if links.is_empty() {
        return styled.into_any_element();
    }
    InteractiveText::new(id, styled)
        .on_click(links, move |index, _, _| {
            if let Some(url) = targets.get(index) {
                let _ = open::that_detached(url);
            }
        })
        .into_any_element()
}

impl Launcher {
    pub(super) fn blocks(&self, id: &'static str, blocks: &[Block]) -> Div {
        let mut page = col()
            .gap_3()
            .text_size(px(14.))
            .text_color(rgb(color(0xdccfdb, 0x463940)));
        for (index, block) in blocks.iter().enumerate() {
            let text = |text| rich(ElementId::from((id, index)), text);
            let element = match block {
                Block::Heading(level, content) => {
                    let size = [26., 21., 18.][usize::from(*level).saturating_sub(1).min(2)];
                    div()
                        .when(index > 0, |d| d.pt_3())
                        .font_family(DISPLAY)
                        .font_weight(FontWeight::BOLD)
                        .text_size(px(size))
                        .line_height(relative(1.2))
                        .text_color(rgb(palette().text))
                        .child(text(content))
                        .into_any_element()
                }
                Block::Paragraph(content) => div().child(text(content)).into_any_element(),
                Block::Item(depth, content) => div()
                    .flex()
                    .gap_3()
                    .pl(px(f32::from(*depth - 1) * 18.))
                    .child(
                        div()
                            .mt(px(8.))
                            .size(px(5.))
                            .flex_shrink_0()
                            .rounded_full()
                            .bg(rgb(palette().accent)),
                    )
                    .child(div().flex_1().min_w_0().child(text(content)))
                    .into_any_element(),
                Block::Code(code) => div()
                    .p_3()
                    .rounded(px(8.))
                    .bg(rgb(palette().background))
                    .font_family(MONO)
                    .text_size(px(12.))
                    .child(code.clone())
                    .into_any_element(),
                Block::Rule => rule().into_any_element(),
                Block::Image { url, link } => {
                    let Some(image) = self.pictures.get(url) else {
                        continue;
                    };
                    let link = link.clone();
                    div()
                        .id((id, index))
                        .flex()
                        .child(
                            img(image)
                                .max_w_full()
                                .max_h(px(420.))
                                .rounded(px(8.))
                                .object_fit(ObjectFit::Contain),
                        )
                        .when_some(link, |d, link| {
                            d.cursor_pointer().on_click(move |_, _, _| {
                                let _ = open::that_detached(&link);
                            })
                        })
                        .into_any_element()
                }
            };
            page = page.child(element);
        }
        page
    }
}
