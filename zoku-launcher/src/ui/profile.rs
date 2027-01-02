//! Popup pengaturan satu profil modpack.
use super::*;
use crate::{
    minecraft,
    prefs::{self, Tuning},
    work::official_root,
};

/// Satu setelan: nama dan penjelasan di kiri, kendalinya di kanan.
pub(super) fn setting(name: &'static str, about: impl Into<SharedString>) -> Div {
    row().gap_4().justify_between().child(
        col()
            .gap_0()
            .flex_1()
            .min_w_0()
            .child(strong(name, 14.))
            .child(label(about, 13., palette().muted)),
    )
}

impl Launcher {
    fn ram_slider(&self, cx: &mut Ui) -> Div {
        const MIN: u8 = 2;
        let value = self.ram();
        let steps = f32::from(self.ram_max - MIN + 1);
        // Tiap GB punya satu sel; tombol geser berada di tengah selnya.
        let center = |gb: u8| (f32::from(gb - MIN) + 0.5) / steps;
        let bar = |from: f32, to: f32, color: u32| {
            div()
                .absolute()
                .top(px(12.))
                .h(px(4.))
                .left(relative(from))
                .w(relative(to - from))
                .rounded_full()
                .bg(rgb(color))
        };
        let mut cells = div().absolute().inset_0().flex();
        for gb in MIN..=self.ram_max {
            let set = move |ui: &mut Self, cx: &mut Ui| {
                if ui.ram() != gb {
                    ui.change_profile(|profile| profile.ram = Some(gb), cx)
                }
            };
            cells = cells.child(
                div()
                    .id(("ram-step", usize::from(gb)))
                    .flex_1()
                    .h_full()
                    .cursor_pointer()
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(move |ui, _, _, cx| set(ui, cx)),
                    )
                    .on_mouse_move(cx.listener(move |ui, e: &gpui::MouseMoveEvent, _, cx| {
                        if e.pressed_button == Some(gpui::MouseButton::Left) {
                            set(ui, cx)
                        }
                    })),
            );
        }
        col()
            .gap_1()
            .child(
                div()
                    .relative()
                    .h(px(28.))
                    .w_full()
                    .child(bar(center(MIN), center(self.ram_max), palette().border))
                    .child(bar(center(MIN), center(value), palette().accent))
                    .child(
                        div()
                            .absolute()
                            .top(px(5.))
                            .left(relative(center(value)))
                            .ml(px(-9.))
                            .size(px(18.))
                            .rounded_full()
                            .bg(rgb(palette().accent))
                            .border_2()
                            .border_color(rgb(palette().text)),
                    )
                    .child(cells),
            )
            .child(
                row()
                    .justify_between()
                    .child(label(format!("{MIN} GB"), 12., palette().muted))
                    .child(label(format!("{} GB", self.ram_max), 12., palette().muted)),
            )
    }

    pub(super) fn profile_popup(&self, tab: ProfileTab, cx: &mut Ui) -> Div {
        let tabs = [
            (
                ProfileTab::Memory,
                t("Memory and Java", "Memori dan Java").into(),
            ),
            (ProfileTab::Window, t("Game window", "Jendela game").into()),
            (ProfileTab::Files, t("Files", "Berkas").into()),
        ];
        let content = match tab {
            ProfileTab::Memory => self.memory_tab(cx),
            ProfileTab::Window => self.window_tab(cx),
            ProfileTab::Files => self.files_tab(cx),
        };
        let version = self
            .installed_label(self.variant)
            .map(|label| format!("Modpack {label}"))
            .unwrap_or_else(|| t("Not installed", "Belum terpasang").into());
        let profiles = Variant::ALL.map(|variant| (variant, variant.title().into()));
        col()
            .gap_4()
            .child(
                col()
                    .gap_0()
                    .child(title(
                        tr!("{} profile", "Profil {}", self.variant.title()),
                        24.,
                    ))
                    .child(label(version, 13., palette().muted)),
            )
            .child(
                row()
                    .justify_between()
                    .child(self.segments(
                        "profile-tab",
                        tabs,
                        tab,
                        |ui, tab, _, cx| {
                            if let Some(Popup::Profile(open)) = ui.popups.last_mut() {
                                *open = tab;
                            }
                            cx.notify()
                        },
                        cx,
                    ))
                    .child(self.segments(
                        "profile-which",
                        profiles,
                        self.variant,
                        |ui, variant, _, cx| ui.choose(variant, cx),
                        cx,
                    )),
            )
            .child(content.min_h(px(300.)))
    }

    fn memory_tab(&self, cx: &mut Ui) -> Div {
        let profile = self.profile();
        let suggested = prefs::suggested_ram(self.variant, self.memory).min(self.ram_max);
        let total = self
            .memory
            .map(|bytes| {
                tr!(
                    "This computer has {} GB. ",
                    "Komputer ini punya {} GB. ",
                    bytes.div_ceil(1 << 30)
                )
            })
            .unwrap_or_default();
        let ram = col()
            .gap_2()
            .child(
                row()
                    .justify_between()
                    .child(strong(t("Game memory", "Memori game"), 14.))
                    .child(
                        title(format!("{} GB", self.ram()), 20.)
                            .text_color(rgb(palette().accent_hover)),
                    ),
            )
            .child(self.ram_slider(cx))
            .child(
                row()
                    .justify_between()
                    .child(label(
                        tr!(
                            "{total}Suggested for this profile: {suggested} GB.",
                            "{total}Saran untuk profil ini {suggested} GB."
                        ),
                        13.,
                        palette().muted,
                    ))
                    .when(profile.ram.is_some_and(|gb| gb != suggested), |d| {
                        d.child(
                            button("ram-reset", t("Use suggested", "Pakai saran"), Tone::Plain)
                                .on_click(cx.listener(|ui, _, _, cx| {
                                    ui.change_profile(|profile| profile.ram = None, cx)
                                })),
                        )
                    }),
            );
        let tunings = [
            (Tuning::Default, t("Default", "Bawaan").into()),
            (Tuning::Smooth, t("Smoother", "Lebih mulus").into()),
            (Tuning::Zgc, "ZGC".into()),
        ];
        let about = match profile.tuning {
            Tuning::Default => t(
                "Standard Java settings. Good for most computers.",
                "Pengaturan Java standar. Cocok untuk kebanyakan komputer.",
            ),
            Tuning::Smooth => t(
                "Shorter pauses, so the game stutters less.",
                "Jeda dibuat lebih pendek supaya game tidak tersendat.",
            ),
            Tuning::Zgc => t(
                "Almost no pauses, but the game needs 8 GB of RAM or more.",
                "Hampir tanpa jeda, tetapi perlu RAM 8 GB atau lebih untuk game.",
            ),
        };
        let args = col()
            .gap_2()
            .child(strong(
                t("Extra Java arguments", "Argumen Java tambahan"),
                14.,
            ))
            .child(self.fields.java_args.clone())
            .children(
                profile
                    .args()
                    .err()
                    .map(|error| label(error.to_string(), 13., color(0xff9d8f, 0xa42823))),
            );
        let java = profile
            .java
            .as_deref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| {
                t(
                    "Java 21 is installed automatically",
                    "Java 21 dipasang otomatis",
                )
                .into()
            });
        col()
            .gap_4()
            .child(ram)
            .child(rule())
            .child(
                setting(t("Java garbage collector", "Pengatur memori Java"), about).child(
                    self.segments(
                        "tuning",
                        tunings,
                        profile.tuning,
                        |ui, tuning, _, cx| {
                            ui.change_profile(|profile| profile.tuning = tuning, cx)
                        },
                        cx,
                    ),
                ),
            )
            .child(args)
            .child(rule())
            .child(
                setting("Java", java)
                    .when(profile.java.is_some(), |d| {
                        d.child(
                            button("java-auto", t("Automatic", "Otomatis"), Tone::Plain).on_click(
                                cx.listener(|ui, _, _, cx| {
                                    ui.change_profile(|profile| profile.java = None, cx)
                                }),
                            ),
                        )
                    })
                    .child(
                        button("java-pick", t("Choose Java", "Pilih Java"), Tone::Plain)
                            .on_click(cx.listener(|ui, _, _, cx| ui.pick_java(cx))),
                    ),
            )
    }

    /// Memilih java.exe sendiri; langsung diperiksa supaya tidak gagal saat bermain.
    fn pick_java(&mut self, cx: &mut Ui) {
        let chosen = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(t("Choose java", "Pilih java").into()),
        });
        let variant = self.variant;
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = chosen.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let java = path.clone();
            let checked = crate::library::quietly(move || minecraft::check_java(&java)).await;
            let _ = this.update(cx, |ui, cx| {
                match checked {
                    Ok(()) if ui.variant == variant => {
                        ui.change_profile(|profile| profile.java = Some(path), cx)
                    }
                    Ok(()) => {}
                    Err(error) => ui.fail(Action::Java, error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn window_tab(&self, cx: &mut Ui) -> Div {
        let profile = self.profile();
        let (full, join) = (profile.fullscreen, profile.join);
        let server = self.join_address.clone().or_else(|| {
            official_root().and_then(|root| minecraft::join_target(None, &root.join("game")))
        });
        let about = match &server {
            Some(address) => tr!(
                "Join {address} once the game opens.",
                "Masuk ke {address} setelah game terbuka."
            ),
            None => t(
                "Works after you install a modpack that includes a server list.",
                "Aktif setelah modpack yang membawa daftar server terpasang.",
            )
            .into(),
        };
        let size = col()
            .gap_2()
            .child(strong(t("Window size", "Ukuran jendela"), 14.))
            .child(
                row()
                    .child(div().w(px(110.)).child(self.fields.width.clone()))
                    .child(label("×", 16., palette().muted))
                    .child(div().w(px(110.)).child(self.fields.height.clone()))
                    .child(label(
                        t(
                            "Leave empty to use Minecraft's default size.",
                            "Kosongkan untuk memakai ukuran bawaan Minecraft.",
                        ),
                        13.,
                        palette().muted,
                    )),
            )
            .when(full, |d| d.opacity(0.45));
        col()
            .gap_4()
            .child(
                setting(
                    t("Full screen", "Layar penuh"),
                    t(
                        "The game fills the screen when it opens.",
                        "Game langsung memenuhi layar saat dibuka.",
                    ),
                )
                .child(switch("fullscreen", full).on_click(cx.listener(
                    move |ui, _, _, cx| ui.change_profile(|profile| profile.fullscreen = !full, cx),
                ))),
            )
            .child(size)
            .child(rule())
            .child(
                setting(
                    t("Join the server right away", "Langsung masuk server"),
                    about,
                )
                .child(switch("join", join).on_click(cx.listener(
                    move |ui, _, _, cx| ui.change_profile(|profile| profile.join = !join, cx),
                ))),
            )
    }

    fn files_tab(&self, cx: &mut Ui) -> Div {
        let folder = |id: &'static str, name: &'static str, path: &'static str, cx: &mut Ui| {
            button(id, name, Tone::Plain)
                .on_click(cx.listener(move |ui, _, _, cx| ui.open_folder(path, cx)))
        };
        let count = self.mods.len() + self.extras.iter().filter(|e| e.enabled).count();
        col()
            .gap_4()
            .child(
                setting(
                    t("Mods folder", "Folder mod"),
                    tr!("{count} mods. Each profile has its own mods folder.", "{count} mod. Tiap profil punya folder mod sendiri."),
                )
                .child(folder("dir-mods", t("Open", "Buka"), "game/mods", cx)),
            )
            .child(
                setting(
                    t("Game folder", "Folder game"),
                    t("Worlds, settings, config, and screenshots. Shared by every profile.", "Dunia, setelan, config, dan tangkapan layar. Dipakai bersama semua profil."),
                )
                .child(folder("dir-game", t("Open", "Buka"), "game", cx)),
            )
            .child(
                setting(t("Screenshots", "Tangkapan layar"), t("Taken with F2 in the game.", "Hasil tombol F2 di dalam game.")).child(folder(
                    "dir-shots",
                    t("Open", "Buka"),
                    "game/screenshots",
                    cx,
                )),
            )
            .child(rule())
            .child(
                setting(
                    t("Verify files", "Verifikasi berkas"),
                    t("Reads every file again and repairs damaged ones. Takes a few minutes.", "Membaca ulang semua berkas dan memperbaiki yang rusak. Perlu beberapa menit."),
                )
                .child(button("verify", t("Verify", "Verifikasi"), Tone::Plain).on_click(
                    cx.listener(|ui, _, w, cx| {
                        if ui.busy.is_none() {
                            ui.close_popup(cx);
                        }
                        ui.act(Action::Verify, w, cx)
                    }),
                )),
            )
            .child(
                setting(
                    t("Reset profile settings", "Kembalikan setelan profil"),
                    t("Memory, Java, and window go back to defaults. Mods and worlds don't change.", "Memori, Java, dan jendela kembali ke bawaan. Mod dan dunia tidak berubah."),
                )
                .child(
                    button("profile-reset", t("Reset", "Kembalikan"), Tone::Plain).on_click(cx.listener(
                        |ui, _, _, cx| {
                            ui.change_profile(|profile| *profile = Default::default(), cx);
                            ui.fill_profile_fields(cx);
                            ui.message = t("Profile settings reset", "Setelan profil dikembalikan").into();
                        },
                    )),
                ),
            )
    }
}
