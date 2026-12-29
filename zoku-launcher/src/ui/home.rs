//! Beranda: keadaan server dan kabar terbaru.
use super::*;
use crate::check::{Note, notes_for};

impl Launcher {
    pub(super) fn home(&self, cx: &mut Ui) -> AnyElement {
        let color = match self.status.as_str() {
            "Online" => LEAF,
            "Pemeliharaan" => LANTERN,
            "Offline" => TORII,
            _ => MUTED,
        };
        let status = match (self.status.as_str(), self.players) {
            ("Online", Some((online, max))) if max > 0 => {
                tr!(
                    "{online} of {max} players online",
                    "{online} dari {max} pemain sedang bermain"
                )
            }
            ("Online", _) => t("Server is online", "Server menyala").into(),
            ("Offline", _) => t("Server is offline", "Server sedang mati").into(),
            ("Pemeliharaan", _) => {
                t("Server is under maintenance", "Server dalam pemeliharaan").into()
            }
            ("Memeriksa…", _) => t("Checking the server…", "Memeriksa server…").into(),
            _ => t("Server status unknown", "Status server belum diketahui").into(),
        };
        let hero = col()
            .gap_3()
            .flex_1()
            .min_w(px(260.))
            .child(
                row().child(
                    row()
                        .h(px(30.))
                        .px_3()
                        .rounded(px(7.))
                        .bg(rgba(0x15111acc))
                        .child(div().size(px(9.)).rounded(px(2.)).bg(rgb(color)))
                        .child(strong(status, 13.)),
                ),
            )
            .child(title("Kazoku Survival", 58.).line_height(relative(1.)))
            .when_some(self.maintenance.clone(), |d, text| {
                d.child(label(text, 15., LANTERN_HOT).max_w(px(460.)))
            })
            .child(label(
                tr!(
                    "Minecraft {} with NeoForge {}",
                    "Minecraft {} dengan NeoForge {}",
                    crate::setup::VERSION,
                    crate::setup::LOADER.trim_start_matches("neoforge-")
                ),
                14.,
                0xdccfdb,
            ));
        let mut news: Vec<Note> = notes_for(&self.notes, Some(self.variant))
            .into_iter()
            .take(2)
            .chain(notes_for(&self.notes, None).into_iter().take(1))
            .collect();
        news.sort_by(|a, b| b.date.cmp(&a.date));
        let mut list = col().gap_1();
        for (index, note) in news.into_iter().enumerate() {
            let kind = if note.launcher {
                format!("Launcher {}", note.version)
            } else {
                format!("Modpack {} {}", self.variant.title(), note.version)
            };
            list = list.child(
                col()
                    .id(("news", index))
                    .gap_0()
                    .w(px(302.))
                    .p_3()
                    .rounded(px(9.))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgba(0xffffff12)))
                    .child(
                        row()
                            .justify_between()
                            .child(label(kind, 12., LANTERN_HOT))
                            .child(label(view::short_date(&note.date), 12., MUTED)),
                    )
                    .child(strong(note.title.clone(), 14.).line_clamp(2))
                    .children(
                        note.body
                            .lines()
                            .map(|line| line.trim().trim_start_matches(['-', '*', ' ']))
                            .filter(|line| !line.is_empty())
                            .take(2)
                            .map(|line| label(line.to_owned(), 13., MUTED).w(px(278.)).truncate()),
                    )
                    .on_click(
                        cx.listener(move |ui, _, w, cx| ui.open(Popup::Notes(note.clone()), w, cx)),
                    ),
            );
        }
        let has_news = !self.notes.is_empty();
        div()
            .size_full()
            .flex()
            .items_end()
            .gap_6()
            .p(px(28.))
            .child(hero)
            .when(has_news, |d| {
                d.child(
                    col()
                        .gap_1()
                        .w(px(320.))
                        .flex_shrink_0()
                        .p_2()
                        .rounded(px(14.))
                        .border_1()
                        .border_color(rgba(0xffffff1c))
                        .bg(rgba(0x15111ae0))
                        .child(strong(t("Latest news", "Kabar terbaru"), 14.).px_3().pt_2())
                        .child(list),
                )
            })
            .into_any_element()
    }
}
