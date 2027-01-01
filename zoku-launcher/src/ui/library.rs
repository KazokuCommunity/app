//! Pustaka: hasil pencarian dan halaman satu proyek.
use super::*;
use crate::{
    catalog::{Card, Kind, PER_PAGE, Release, Sort, Source},
    library::{Owned, Project, Tab},
    packs,
};

impl Launcher {
    pub(super) fn library_page(&self, cx: &mut Ui) -> Div {
        if self.library.open.is_some() {
            return self.project_page(cx);
        }
        let library = &self.library;
        let kinds = Kind::ALL.map(|kind| (kind, kind.name().into()));
        let sources = Source::ALL.map(|source| (source, source.name().into()));
        let filters = row()
            .flex_shrink_0()
            .flex_wrap()
            .pb_3()
            .child(self.segments(
                "kind",
                kinds,
                library.kind,
                |ui, kind, _, cx| {
                    ui.library.kind = kind;
                    ui.search(0, cx)
                },
                cx,
            ))
            .child(self.segments(
                "source",
                sources,
                library.source,
                |ui, source, _, cx| {
                    ui.library.source = source;
                    ui.search(0, cx)
                },
                cx,
            ))
            .child(div().flex_1())
            .child(self.sort_picker(cx));
        let search = row()
            .flex_shrink_0()
            .pb_3()
            .child(div().flex_1().child(self.fields.query.clone()))
            .child(
                button("search", t("Search", "Cari"), Tone::Primary)
                    .h(px(38.))
                    .on_click(cx.listener(|ui, _, _, cx| ui.search(0, cx))),
            );
        let content = match &library.hits {
            Load::Done(hits) if hits.is_empty() => empty(
                "search",
                tr!(
                    "No {} found for Minecraft {}. Try other words, or switch sites.", "Tidak ada {} yang cocok untuk Minecraft {}. Coba kata lain, atau ganti situsnya.",
                    library.kind.name().to_lowercase(),
                    crate::setup::VERSION
                ),
            )
            .into_any_element(),
            Load::Done(hits) => {
                let mut list = col().gap_2().pb_5().pr_3();
                if library.kind == Kind::Shader && !packs::shader_ready(&self.mods) {
                    list = list.child(self.shader_hint());
                }
                for (index, card) in hits.iter().enumerate() {
                    list = list.child(self.hit(index, card, cx));
                }
                scroll(
                    "library-scroll",
                    &library.scroll,
                    list.child(self.pager(cx)),
                )
                .into_any_element()
            }
            state => self
                .waiting(state, |ui, _, _, cx| ui.search(ui.library.offset, cx), cx)
                .unwrap_or_else(div)
                .into_any_element(),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.heading(t("Library", "Pustaka")))
            .child(search)
            .child(filters)
            .child(content)
    }

    pub(super) fn shader_hint(&self) -> Div {
        row()
            .gap_3()
            .p_3()
            .rounded(px(9.))
            .bg(rgb(color(0x3a2a14, 0xffedda)))
            .child(icon("sun", 18., palette().accent_hover))
            .child(
                label(
                    t("Shaders only show in the game with the Iris mod installed. Find Iris in the Mods tab, or use a profile that includes it.", "Shader baru terlihat di game bila mod Iris terpasang. Cari Iris di tab Mod, atau pakai profil yang sudah membawanya."),
                    13.,
                    color(0xffd9ae, 0x773c16),
                )
                .flex_1()
                .min_w_0(),
            )
    }

    fn sort_picker(&self, cx: &mut Ui) -> Div {
        let open = self.menu == Some(Menu::Sort);
        let mut picker = div().relative().child(
            row()
                .id("sort")
                .h(px(36.))
                .px_3()
                .rounded(px(9.))
                .border_1()
                .border_color(rgb(if open {
                    palette().accent
                } else {
                    palette().border
                }))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(palette().raised)))
                .child(label(self.library.sort.name(), 13., palette().text))
                .child(icon("down", 13., palette().muted))
                .on_click(cx.listener(|ui, _, _, cx| {
                    ui.menu = (ui.menu != Some(Menu::Sort)).then_some(Menu::Sort);
                    cx.notify()
                })),
        );
        if open {
            let mut menu = col().gap_1().p_2();
            for (index, sort) in Sort::ALL.into_iter().enumerate() {
                menu = menu.child(
                    row()
                        .id(("menu-sort", index))
                        .h(px(36.))
                        .px_3()
                        .rounded(px(7.))
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(palette().raised)))
                        .child(label(
                            sort.name(),
                            13.,
                            if sort == self.library.sort {
                                palette().accent
                            } else {
                                palette().text
                            },
                        ))
                        .on_click(cx.listener(move |ui, _, _, cx| {
                            ui.menu = None;
                            ui.library.sort = sort;
                            ui.search(0, cx)
                        })),
                );
            }
            picker = picker.child(
                deferred(
                    div()
                        .absolute()
                        .right_0()
                        .top(px(42.))
                        .w(px(200.))
                        .rounded(px(10.))
                        .border_1()
                        .border_color(rgb(palette().border))
                        .bg(rgb(palette().surface))
                        .shadow_lg()
                        .occlude()
                        .on_mouse_down_out(cx.listener(|ui, _, _, cx| {
                            ui.menu = None;
                            cx.notify()
                        }))
                        .child(menu),
                )
                .with_priority(1),
            );
        }
        picker
    }

    fn picture(&self, card: &Card, size: f32) -> Div {
        let place = div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .size(px(size))
            .rounded(px(size / 6.))
            .overflow_hidden()
            .bg(rgb(palette().raised));
        match card.icon.as_deref().and_then(|url| self.pictures.get(url)) {
            Some(image) => place.child(
                img(image)
                    .size(px(size))
                    .rounded(px(size / 6.))
                    .object_fit(ObjectFit::Cover),
            ),
            None => place.child(icon(
                match card.kind {
                    Kind::Mod => "cube",
                    Kind::Shader => "sun",
                    Kind::Resource => "picture",
                },
                size * 0.45,
                palette().muted,
            )),
        }
    }

    /// Tombol pasang, atau alasan kenapa tidak perlu dipasang.
    fn install_button(&self, id: ElementId, card: &Card, cx: &mut Ui) -> AnyElement {
        match self.owned(card) {
            Owned::Installed => unavailable(t("Installed", "Terpasang")).into_any_element(),
            Owned::InPack => unavailable(t("In modpack", "Di modpack")).into_any_element(),
            Owned::No if self.playing => {
                unavailable(t("Close the game first", "Tutup game dulu")).into_any_element()
            }
            Owned::No if self.busy.is_some() => unavailable(t("Wait", "Tunggu")).into_any_element(),
            Owned::No => {
                let card = card.clone();
                button(id, t("Install", "Pasang"), Tone::Primary)
                    .on_click(cx.listener(move |ui, _, _, cx| {
                        cx.stop_propagation();
                        ui.add_from_library(&card, None, cx)
                    }))
                    .into_any_element()
            }
        }
    }

    fn hit(&self, index: usize, card: &Card, cx: &mut Ui) -> impl IntoElement {
        let open = card.clone();
        row()
            .id(("hit", index))
            .p_3()
            .gap_4()
            .rounded(px(12.))
            .bg(rgb(palette().surface))
            .border_1()
            .border_color(rgb(palette().surface))
            .cursor_pointer()
            .hover(|d| {
                d.border_color(rgb(palette().border))
                    .bg(rgb(color(0x271f2c, 0xf4ece4)))
            })
            .child(self.picture(card, 60.))
            .child(
                col()
                    .gap(px(2.))
                    .flex_1()
                    .min_w_0()
                    .child(
                        row()
                            .child(strong(card.title.clone(), 15.).truncate())
                            .child(
                                label(tr!("by {}", "oleh {}", card.author), 12., palette().muted)
                                    .flex_shrink_0()
                                    .max_w(px(180.))
                                    .truncate(),
                            ),
                    )
                    .child(
                        label(card.summary.clone(), 13., color(0xdccfdb, 0x463940)).line_clamp(2),
                    )
                    .child(
                        row()
                            .gap_3()
                            .child(label(
                                tr!("{} downloads", "{} unduhan", view::compact(card.downloads)),
                                12.,
                                palette().muted,
                            ))
                            .child(label(
                                tr!(
                                    "Updated {}",
                                    "Diperbarui {}",
                                    view::short_date(&card.updated)
                                ),
                                12.,
                                palette().muted,
                            )),
                    ),
            )
            .child(self.install_button(("add", index).into(), card, cx))
            .on_click(cx.listener(move |ui, _, _, cx| ui.open_project(open.clone(), cx)))
    }

    fn pager(&self, cx: &mut Ui) -> Div {
        let (page, pages) = self.pages();
        let offset = self.library.offset;
        row()
            .justify_center()
            .pt_2()
            .when(page > 1, |d| {
                d.child(
                    button("page-back", t("Previous", "Sebelumnya"), Tone::Plain).on_click(
                        cx.listener(move |ui, _, _, cx| {
                            ui.search(offset.saturating_sub(PER_PAGE), cx)
                        }),
                    ),
                )
            })
            .child(
                label(
                    tr!("Page {page} of {pages}", "Halaman {page} dari {pages}"),
                    13.,
                    palette().muted,
                )
                .px_3(),
            )
            .when(page < pages, |d| {
                d.child(
                    button("page-next", t("Next", "Berikutnya"), Tone::Plain).on_click(
                        cx.listener(move |ui, _, _, cx| ui.search(offset + PER_PAGE, cx)),
                    ),
                )
            })
    }

    // Halaman proyek.

    fn project_page(&self, cx: &mut Ui) -> Div {
        let Some(card) = &self.library.open else {
            return div();
        };
        let page_url = match &self.library.project {
            Load::Done(project) => Some(project.detail.page.clone()),
            _ => None,
        };
        let head = row()
            .flex_shrink_0()
            .gap_4()
            .py_4()
            .child(self.picture(card, 76.))
            .child(
                col()
                    .gap_1()
                    .flex_1()
                    .min_w_0()
                    .child(title(card.title.clone(), 26.).truncate())
                    .child(
                        label(card.summary.clone(), 14., color(0xdccfdb, 0x463940)).line_clamp(2),
                    )
                    .child(
                        row()
                            .gap_3()
                            .when(!card.author.is_empty(), |d| {
                                d.child(label(
                                    tr!("by {}", "oleh {}", card.author),
                                    12.,
                                    palette().muted,
                                ))
                            })
                            .child(label(
                                tr!("{} downloads", "{} unduhan", view::compact(card.downloads)),
                                12.,
                                palette().muted,
                            ))
                            .child(label(
                                tr!(
                                    "Updated {}",
                                    "Diperbarui {}",
                                    view::short_date(&card.updated)
                                ),
                                12.,
                                palette().muted,
                            )),
                    ),
            )
            .child(self.install_button("project-add".into(), card, cx));
        let top = row()
            .flex_shrink_0()
            .justify_between()
            .h(px(48.))
            .child(
                button(
                    "project-back",
                    t("Back to results", "Kembali ke hasil"),
                    Tone::Plain,
                )
                .on_click(cx.listener(|ui, _, _, cx| {
                    ui.library.open = None;
                    cx.notify()
                })),
            )
            .when_some(page_url, |d, url| {
                d.child(
                    button(
                        "project-web",
                        tr!("Open on {}", "Buka di {}", card.source.name()),
                        Tone::Plain,
                    )
                    .on_click(cx.listener(move |ui, _, _, cx| ui.open_link(&url, cx))),
                )
            });
        let content = match &self.library.project {
            Load::Done(project) => self.project_body(project, cx),
            state => {
                let card = card.clone();
                self.waiting(
                    state,
                    move |ui, _, _, cx| ui.open_project(card.clone(), cx),
                    cx,
                )
                .unwrap_or_else(div)
            }
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .pt_2()
            .child(top)
            .child(head)
            .child(content)
    }

    fn project_body(&self, project: &Project, cx: &mut Ui) -> Div {
        let shots = project.detail.gallery.len();
        let mut tabs = vec![(Tab::About, t("Description", "Deskripsi").into())];
        if shots > 0 {
            tabs.push((
                Tab::Gallery,
                tr!("Gallery ({shots})", "Galeri ({shots})").into(),
            ));
        }
        tabs.push((Tab::Versions, t("Versions", "Versi").into()));
        let content = match self.library.tab {
            Tab::About if project.blocks.is_empty() => empty(
                "log",
                t(
                    "The author hasn't written a description yet.",
                    "Pembuatnya belum menulis penjelasan.",
                ),
            ),
            Tab::About => self.blocks("body", &project.blocks),
            Tab::Gallery => self.gallery(project),
            Tab::Versions => self.versions(project, cx),
        };
        let mut side = col().gap_3().w(px(210.)).flex_shrink_0();
        if !project.detail.card.categories.is_empty() {
            let mut tags = row().flex_wrap().gap_1();
            for name in project.detail.card.categories.iter().take(8) {
                tags = tags.child(chip(name.replace('-', " "), palette().muted));
            }
            side = side
                .child(strong(t("Categories", "Kategori"), 13.))
                .child(tags);
        }
        if !project.detail.links.is_empty() {
            side = side.child(strong(t("Links", "Tautan"), 13.));
            for (index, (name, url)) in project.detail.links.iter().enumerate() {
                let url = url.clone();
                side = side.child(
                    row()
                        .id(("project-link", index))
                        .cursor_pointer()
                        .hover(|d| d.opacity(0.8))
                        .child(icon("external", 14., palette().accent_hover))
                        .child(label(name.clone(), 13., palette().accent_hover))
                        .on_click(cx.listener(move |ui, _, _, cx| ui.open_link(&url, cx))),
                );
            }
        }
        if !project.detail.license.is_empty() {
            side = side
                .child(strong(t("License", "Lisensi"), 13.))
                .child(label(project.detail.license.clone(), 13., palette().muted));
        }
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(row().flex_shrink_0().pb_3().child(self.segments(
                "project-tab",
                tabs,
                self.library.tab,
                |ui, tab, _, cx| ui.show_tab(tab, cx),
                cx,
            )))
            .child(scroll(
                "project-scroll",
                &self.library.page_scroll,
                div()
                    .flex()
                    .gap_6()
                    .pb_6()
                    .pr_4()
                    .child(div().flex_1().min_w_0().child(content))
                    .child(side),
            ))
    }

    fn gallery(&self, project: &Project) -> Div {
        let mut grid = div().grid().grid_cols(2).gap_3();
        for shot in project.detail.gallery.iter().take(24) {
            let picture = div()
                .h(px(180.))
                .w_full()
                .rounded(px(10.))
                .overflow_hidden()
                .bg(rgb(palette().surface))
                .when_some(self.pictures.get(&shot.url), |d, image| {
                    d.child(
                        img(image)
                            .size_full()
                            .rounded(px(10.))
                            .object_fit(ObjectFit::Cover),
                    )
                });
            grid = grid.child(
                col()
                    .gap_1()
                    .child(picture)
                    .when(!shot.title.is_empty(), |d| {
                        d.child(label(shot.title.clone(), 12., palette().muted).truncate())
                    }),
            );
        }
        grid
    }

    fn versions(&self, project: &Project, cx: &mut Ui) -> Div {
        let list = match &project.releases {
            Load::Done(list) if list.is_empty() => {
                return empty(
                    "cube",
                    tr!(
                        "There's no version for Minecraft {}{} yet.",
                        "Belum ada versi untuk Minecraft {}{}.",
                        crate::setup::VERSION,
                        if project.detail.card.kind == Kind::Mod {
                            " NeoForge"
                        } else {
                            ""
                        }
                    ),
                );
            }
            Load::Done(list) => list,
            Load::Failed(error) => return empty("warning", error.clone()),
            _ => return empty("refresh", t("Loading versions…", "Memuat versi…")),
        };
        let mut rows = col().gap_0();
        for (index, release) in list.iter().take(40).enumerate() {
            rows = rows.child(self.version(index, release, &project.detail.card, cx));
        }
        rows
    }

    fn version(&self, index: usize, release: &Release, card: &Card, cx: &mut Ui) -> Div {
        let saved = self
            .extras
            .iter()
            .map(|e| (&e.project, &e.version))
            .chain(self.saved_packs.iter().map(|s| (&s.project, &s.version)))
            .any(|(project, version)| *project == card.id && *version == release.id);
        // Mod yang sudah ada dihapus dulu, supaya dependensinya tetap benar.
        let blocked = card.kind == Kind::Mod && self.owned(card) != Owned::No;
        let action =
            if saved {
                unavailable(t("In use", "Dipakai")).into_any_element()
            } else if release.file.url.is_none() {
                unavailable(t("Website only", "Hanya di situsnya")).into_any_element()
            } else if blocked || self.busy.is_some() {
                div().into_any_element()
            } else {
                let (card, id) = (card.clone(), release.id.clone());
                button(("version", index), t("Install", "Pasang"), Tone::Plain)
                    .on_click(cx.listener(move |ui, _, _, cx| {
                        ui.add_from_library(&card, Some(id.clone()), cx)
                    }))
                    .into_any_element()
            };
        row()
            .py_3()
            .gap_4()
            .border_b_1()
            .border_color(rgb(palette().raised))
            .child(
                col()
                    .gap_0()
                    .flex_1()
                    .min_w_0()
                    .child(strong(release.name.clone(), 14.).truncate())
                    .child(label(release.file.name.clone(), 12., palette().muted).truncate()),
            )
            .when(!release.stable, |d| {
                d.child(chip(t("Beta", "Uji coba"), palette().accent_hover))
            })
            .child(label(view::short_date(&release.date), 12., palette().muted).flex_shrink_0())
            .child(
                label(view::size(release.file.size), 12., palette().muted)
                    .flex_shrink_0()
                    .w(px(70.)),
            )
            .child(action)
    }
}
