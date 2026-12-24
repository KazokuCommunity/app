//! Halaman Mod: daftar terpasang dan pencarian Modrinth.
use super::*;
use gpui::{ElementId, Stateful};

/// Tombol kecil di baris daftar; `id` boleh berbeda tiap baris.
fn small(id: impl Into<ElementId>, name: &'static str) -> Stateful<Div> {
    row()
        .id(id)
        .px_3()
        .h(px(30.))
        .flex_shrink_0()
        .rounded(px(8.))
        .bg(rgb(0x30292e))
        .border_1()
        .border_color(rgb(0x4c464a))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(0x493329)).border_color(rgb(ORANGE)))
        .child(strong(name, 12.))
}
fn line() -> Div {
    row()
        .justify_between()
        .gap_3()
        .py_2()
        .border_t_1()
        .border_color(rgb(LINE))
}

impl Launcher {
    fn tab(
        &self,
        id: &'static str,
        name: String,
        searching: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = self.searching == searching;
        row()
            .id(id)
            .px_4()
            .h(px(34.))
            .rounded_full()
            .cursor_pointer()
            .border_1()
            .border_color(rgb(if active { ORANGE } else { LINE }))
            .bg(rgb(if active { 0x3a2620 } else { CARD }))
            .child(strong(name, 13.))
            .on_click(cx.listener(move |ui, _, _, cx| ui.act(Action::ModsTab(searching), cx)))
    }

    pub(super) fn mods(&self, cx: &mut Context<Self>) -> Div {
        let count = self.mods.len() + self.extras.len();
        let body = col().gap_3().child(
            row()
                .child(self.tab("tab-installed", format!("Terpasang ({count})"), false, cx))
                .child(self.tab("tab-search", "Cari di Modrinth".into(), true, cx)),
        );
        if self.searching {
            body.child(self.search_tab(cx))
        } else {
            self.installed_tab(body, cx)
        }
    }

    fn installed_tab(&self, mut body: Div, cx: &mut Context<Self>) -> Div {
        if !self.extras.is_empty() {
            let mut list = card().gap_2().child(
                row()
                    .justify_between()
                    .child(strong("Mod tambahan", 17.))
                    .when(self.extras.iter().any(|e| e.enabled), |d| {
                        d.child(button(
                            "disable-all",
                            "Matikan semua",
                            Action::DisableMods,
                            cx,
                        ))
                    }),
            );
            for (index, extra) in self.extras.iter().enumerate() {
                let (project, enabled) = (extra.project.clone(), extra.enabled);
                let gone = extra.project.clone();
                list = list.child(
                    line()
                        .child(
                            col()
                                .gap_0()
                                .flex_1()
                                .min_w_0()
                                .child(label(
                                    extra.title.clone(),
                                    14.,
                                    if enabled { TEXT } else { DIM },
                                ))
                                .child(
                                    label(
                                        if enabled {
                                            extra.file.clone()
                                        } else {
                                            format!("Dimatikan · {}", extra.file)
                                        },
                                        11.,
                                        DIM,
                                    )
                                    .truncate(),
                                ),
                        )
                        .child(
                            small(
                                ("toggle", index),
                                if enabled { "Matikan" } else { "Nyalakan" },
                            )
                            .on_click(cx.listener(
                                move |ui, _, _, cx| {
                                    ui.change_mods(
                                        |root| extras::set_enabled(root, &project, !enabled),
                                        cx,
                                    )
                                },
                            )),
                        )
                        .child(small(("remove", index), "Hapus").on_click(cx.listener(
                            move |ui, _, _, cx| {
                                ui.change_mods(|root| extras::remove(root, &gone), cx)
                            },
                        ))),
                );
            }
            body = body.child(list);
        }
        let mut list = card().gap_2().child(
            row()
                .justify_between()
                .flex_wrap()
                .child(strong("Mod modpack", 17.))
                .child(label("Terkunci · dikelola server", 12., DIM)),
        );
        if self.mods.is_empty() {
            list = list.child(label(
                "Belum ada mod di komputer ini. Tekan UNDUH untuk memasang modpack.",
                13.,
                DIM,
            ));
        }
        for name in &self.mods {
            list = list.child(
                line()
                    .child(label(name.clone(), 14., TEXT).min_w_0().truncate())
                    .child(icon("lock", DIM)),
            );
        }
        body = body.child(list);
        if crate::SUPPORT {
            body = body.child(self.choices(cx));
            if self.selected != 0 {
                body = body.child(
                    row()
                        .flex_wrap()
                        .child(button("folder", "Mod tambahan", Action::Folder, cx))
                        .child(button("archive", "Arsipkan", Action::Archive, cx)),
                );
            }
        }
        body
    }

    fn search_tab(&self, cx: &mut Context<Self>) -> Div {
        let text = if self.query.is_empty() && !self.typing_query {
            label("Cari mod, misalnya Jade", 13., DIM)
        } else {
            let cursor = if self.typing_query { "▏" } else { "" };
            label(format!("{}{cursor}", self.query), 13., TEXT)
        };
        let input = row()
            .id("mod-query")
            .cursor_pointer()
            .flex_1()
            .min_w_0()
            .h(px(37.))
            .px_3()
            .rounded(px(9.))
            .border_1()
            .border_color(rgb(if self.typing_query { ORANGE } else { LINE }))
            .bg(rgb(BG))
            .overflow_hidden()
            .child(text)
            .on_click(cx.listener(|ui, _, window, cx| {
                ui.typing_query = true;
                ui.typing_args = false;
                ui.editing = false;
                ui.focus.focus(window);
                cx.notify();
            }));
        let mut body = col().gap_3().child(row().child(input).child(button(
            "mod-search",
            "Cari",
            Action::Search,
            cx,
        )));
        let hits = match &self.search {
            Search::Idle => return body,
            Search::Busy => return body.child(label("Mencari…", 13., DIM)),
            Search::Failed(error) => return body.child(label(error.clone(), 13., AMBER)),
            Search::Done(hits) => hits,
        };
        let mut list = card().gap_2().child(label(
            format!(
                "Mod untuk Minecraft {} NeoForge, sisi pemain. Mod curang tidak disaring.",
                setup::VERSION
            ),
            12.,
            DIM,
        ));
        if hits.is_empty() {
            list = list.child(label("Tidak ada hasil.", 13., DIM));
        }
        for (index, hit) in hits.iter().enumerate() {
            list = list.child(self.result(index, hit, cx));
        }
        body = body.child(list);
        body
    }

    fn result(&self, index: usize, hit: &modrinth::Hit, cx: &mut Context<Self>) -> Div {
        let picture = div()
            .size(px(40.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(8.))
            .bg(rgb(BG));
        let picture = match self.icons.get(&hit.project_id) {
            Some(image) => picture.child(img(image.clone()).size(px(40.)).rounded(px(8.))),
            None => picture.child(icon("cube", DIM)),
        };
        let project = hit.project_id.clone();
        let state = if self.extras.iter().any(|e| e.project == hit.project_id) {
            label("Terpasang", 12., AMBER).into_any_element()
        } else if self.official.contains(&hit.project_id) {
            label("Di modpack", 12., DIM).into_any_element()
        } else if self.busy.is_some() {
            label("Tunggu", 12., DIM).into_any_element()
        } else {
            small(("add", index), "Pasang")
                .on_click(cx.listener(move |ui, _, _, cx| ui.add_mod(project.clone(), cx)))
                .into_any_element()
        };
        line()
            .child(picture)
            .child(
                col()
                    .gap_0()
                    .flex_1()
                    .min_w_0()
                    .child(strong(hit.title.clone(), 14.))
                    .child(label(
                        format!(
                            "oleh {} · {} unduhan",
                            hit.author,
                            view::compact(hit.downloads)
                        ),
                        11.,
                        DIM,
                    ))
                    .child(label(hit.description.clone(), 12., TEXT).truncate()),
            )
            .child(state)
    }
}
