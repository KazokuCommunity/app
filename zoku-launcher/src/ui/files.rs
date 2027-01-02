//! Halaman Terpasang: mod, shader, dan resource pack yang ada di komputer ini.
use super::*;
use crate::{catalog::Kind, extras, packs, work::SUPPORT};

fn line(name: &str, detail: String, dim: bool) -> Div {
    row()
        .px_4()
        .py(px(10.))
        .gap_3()
        .border_b_1()
        .border_color(rgb(palette().raised))
        .child(
            col()
                .gap_0()
                .flex_1()
                .min_w_0()
                .child(
                    label(
                        name.to_owned(),
                        14.,
                        if dim { palette().muted } else { palette().text },
                    )
                    .font_weight(FontWeight::MEDIUM)
                    .truncate(),
                )
                .when(!detail.is_empty(), |d| {
                    d.child(label(detail, 12., palette().muted).truncate())
                }),
        )
}
fn group(name: impl Into<SharedString>, hint: impl Into<SharedString>) -> Div {
    row()
        .justify_between()
        .pt_4()
        .pb_2()
        .child(strong(name, 15.))
        .child(label(hint, 12., palette().muted))
}
fn sheet() -> Div {
    div()
        .rounded(px(12.))
        .overflow_hidden()
        .bg(rgb(palette().surface))
}

impl Launcher {
    pub(super) fn files_page(&self, cx: &mut Ui) -> Div {
        let count = |kind| match kind {
            Kind::Mod => self.mods.len() + self.extras.len(),
            Kind::Shader => self.shaders.len(),
            Kind::Resource => self.resources.len(),
        };
        let tabs =
            Kind::ALL.map(|kind| (kind, format!("{} ({})", kind.name(), count(kind)).into()));
        let kind = self.files_kind;
        let folder = match kind {
            Kind::Mod => "game/mods",
            Kind::Shader => "game/shaderpacks",
            Kind::Resource => "game/resourcepacks",
        };
        let actions = row()
            .child(
                button("files-folder", t("Open folder", "Buka folder"), Tone::Plain)
                    .on_click(cx.listener(move |ui, _, _, cx| ui.open_folder(folder, cx))),
            )
            .child(
                button(
                    "files-more",
                    tr!("Find {}", "Cari {}", kind.name().to_lowercase()),
                    Tone::Primary,
                )
                .on_click(cx.listener(move |ui, _, _, cx| {
                    ui.library.kind = kind;
                    ui.library.open = None;
                    ui.go(Page::Library, cx);
                    ui.search(0, cx)
                })),
            );
        let content = match kind {
            Kind::Mod => self.mod_list(cx),
            Kind::Shader => self.pack_list(&self.shaders, cx),
            Kind::Resource => self.pack_list(&self.resources, cx),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.heading(t("Installed", "Terpasang")).child(actions))
            .child(row().flex_shrink_0().pb_2().child(self.segments(
                "files-kind",
                tabs,
                kind,
                |ui, kind, _, cx| {
                    ui.files_kind = kind;
                    cx.notify()
                },
                cx,
            )))
            .child(scroll(
                ("files-scroll", kind as usize),
                &self.files_scroll,
                content.pr_3().pb_6(),
            ))
    }

    fn mod_list(&self, cx: &mut Ui) -> Div {
        let mut page = col().gap_0();
        if self.mods.is_empty() && self.extras.is_empty() {
            return page.child(empty(
                "cube",
                tr!(
                    "The {} profile has no mods yet. Press DOWNLOAD to install the modpack.",
                    "Profil {} belum punya mod. Tekan UNDUH untuk memasang modpack.",
                    self.variant.title()
                ),
            ));
        }
        page = page.child(group(
            t("Your extras", "Tambahan Anda"),
            tr!(
                "Only for the {} profile",
                "Hanya untuk profil {}",
                self.variant.title()
            ),
        ));
        if self.extras.is_empty() {
            page = page.child(
                sheet().child(
                    label(
                        t(
                            "Nothing yet. Mods you install from the Library appear here.",
                            "Belum ada. Mod yang Anda pasang dari Pustaka muncul di sini.",
                        ),
                        13.,
                        palette().muted,
                    )
                    .p_4(),
                ),
            );
        } else {
            let available = match &self.extra_updates {
                Load::Done((updates, failures)) => {
                    page = page.child(
                        label(
                            if *failures == 0 {
                                tr!(
                                    "{} mod updates available",
                                    "{} update mod tersedia",
                                    updates.len()
                                )
                            } else {
                                tr!(
                                    "{} updates found. Could not check {failures} mods.",
                                    "{} update ditemukan. {failures} mod gagal diperiksa.",
                                    updates.len()
                                )
                            },
                            13.,
                            palette().muted,
                        )
                        .pb_2(),
                    );
                    updates.as_slice()
                }
                _ => &[],
            };
            page = page.child(
                row()
                    .pb_2()
                    .child(if matches!(self.extra_updates, Load::Busy) {
                        unavailable(t("Checking mods…", "Memeriksa mod…")).into_any_element()
                    } else {
                        button(
                            "check-mod-updates",
                            t("Check mod updates", "Cek update mod"),
                            Tone::Plain,
                        )
                        .on_click(cx.listener(|ui, _, _, cx| ui.check_extra_updates(cx)))
                        .into_any_element()
                    }),
            );
            let mut list = sheet();
            for (index, extra) in self.extras.iter().enumerate() {
                let (project, gone, on) =
                    (extra.project.clone(), extra.project.clone(), extra.enabled);
                list = list.child(
                    line(
                        &extra.title,
                        format!("{} · {}", extra.source.name(), extra.file),
                        !on,
                    )
                    .when_some(
                        available
                            .iter()
                            .find(|update| {
                                update.installed.source == extra.source
                                    && update.installed.project == extra.project
                                    && update.installed.version == extra.version
                            })
                            .cloned(),
                        |d, update| {
                            let label = tr!("Update {}", "Update {}", update.release.name);
                            d.child(if self.busy.is_some() {
                                unavailable(label).into_any_element()
                            } else {
                                button(("extra-update", index), label, Tone::Primary)
                                    .on_click(cx.listener(move |ui, _, _, cx| {
                                        ui.update_extra(update.clone(), cx)
                                    }))
                                    .into_any_element()
                            })
                        },
                    )
                    .child(switch(("extra", index), on).on_click(cx.listener(
                        move |ui, _, _, cx| {
                            ui.change_files(|root| extras::set_enabled(root, &project, !on), cx)
                        },
                    )))
                    .child(
                        icon_button(("extra-gone", index), "trash").on_click(cx.listener(
                            move |ui, _, _, cx| {
                                ui.change_files(|root| extras::remove(root, &gone), cx)
                            },
                        )),
                    ),
                );
            }
            page = page.child(list);
        }
        page = page.child(group(
            tr!(
                "From the modpack ({})",
                "Bawaan modpack ({})",
                self.mods.len()
            ),
            t("Managed by the server admins", "Diatur admin server"),
        ));
        let mut list = sheet();
        if self.mods.is_empty() {
            list = list.child(
                label(
                    t(
                        "Not installed. Press DOWNLOAD to install it.",
                        "Belum terpasang. Tekan UNDUH untuk memasangnya.",
                    ),
                    13.,
                    palette().muted,
                )
                .p_4(),
            );
        }
        for name in &self.mods {
            list = list.child(
                line(name.trim_end_matches(".jar"), String::new(), false).child(icon(
                    "lock",
                    15.,
                    palette().muted,
                )),
            );
        }
        page = page.child(list);
        if SUPPORT {
            page = page.child(self.custom_profiles(cx));
        }
        page
    }

    fn pack_list(&self, items: &[packs::Item], cx: &mut Ui) -> Div {
        let kind = self.files_kind;
        let mut page = col().gap_3().pt_2();
        if items.is_empty() {
            return page.child(empty(
                if kind == Kind::Shader {
                    "sun"
                } else {
                    "picture"
                },
                tr!(
                    "No {} yet. Install some from the Library, or put the ZIP in this folder.",
                    "Belum ada {}. Pasang dari Pustaka, atau taruh ZIP-nya di folder ini.",
                    kind.name().to_lowercase()
                ),
            ));
        }
        if kind == Kind::Shader && !packs::shader_ready(&self.mods) {
            page = page.child(self.shader_hint());
        }
        page = page.child(label(
            if kind == Kind::Shader {
                t(
                    "Only one shader can be used at a time. Applies to every profile.",
                    "Hanya satu shader yang bisa dipakai. Berlaku untuk semua profil.",
                )
            } else {
                t(
                    "Packs that are on load with the game. Applies to every profile.",
                    "Yang menyala dipakai saat game dibuka. Berlaku untuk semua profil.",
                )
            },
            13.,
            palette().muted,
        ));
        let mut list = sheet();
        for (index, item) in items.iter().enumerate() {
            let (file, gone, on) = (item.file.clone(), item.file.clone(), item.active);
            let detail = if item.size > 0 {
                format!("{} · {}", view::size(item.size), item.file)
            } else {
                format!("Folder · {}", item.file)
            };
            list = list.child(
                line(&item.title, detail, !on)
                    .child(switch(("pack", index), on).on_click(cx.listener(
                        move |ui, _, _, cx| {
                            ui.change_files(
                                |root| {
                                    packs::set_active(root, kind, &file, !on)?;
                                    Ok(if on {
                                        t("No longer in use", "Tidak dipakai lagi")
                                    } else {
                                        t(
                                            "Will be used when the game opens",
                                            "Dipakai saat game dibuka",
                                        )
                                    }
                                    .into())
                                },
                                cx,
                            )
                        },
                    )))
                    .child(
                        icon_button(("pack-gone", index), "trash").on_click(cx.listener(
                            move |ui, _, _, cx| {
                                ui.change_files(|root| packs::remove(root, kind, &gone), cx)
                            },
                        )),
                    ),
            );
        }
        page.child(list)
    }

    /// Profil kustom, ditunda bersama Support; lihat docs/RENCANA.md.
    fn custom_profiles(&self, cx: &mut Ui) -> Div {
        let mut actions = row().pt_4().flex_wrap();
        for (id, name, action) in [
            (
                "custom-next",
                t("Next profile", "Profil berikutnya"),
                Action::Next,
            ),
            ("custom-add", t("Create custom", "Buat kustom"), Action::Add),
            (
                "custom-folder",
                t("Extra mods", "Mod tambahan"),
                Action::Folder,
            ),
            ("custom-archive", t("Archive", "Arsipkan"), Action::Archive),
        ] {
            actions = actions.child(
                button(id, name, Tone::Plain)
                    .on_click(cx.listener(move |ui, _, w, cx| ui.act(action, w, cx))),
            );
        }
        let account = match &self.session {
            crate::work::Session::Account(client) => (
                tr!("Sign out of {}", "Keluar dari {}", client.name),
                Action::Logout,
            ),
            _ => (
                t("Sign in to ZokuAccount", "Masuk ZokuAccount").into(),
                Action::Login,
            ),
        };
        actions.child(
            button("custom-account", account.0, Tone::Plain)
                .on_click(cx.listener(move |ui, _, w, cx| ui.act(account.1, w, cx))),
        )
    }
}
