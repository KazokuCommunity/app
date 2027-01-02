//! Semua popup selain pengaturan profil.
use super::{profile::setting, *};
use crate::{
    Document,
    check::Note,
    crash::Crash,
    lang::{Lang, indonesian},
    markup::{Block, markdown},
    problem::Problem,
};
use std::sync::LazyLock;

type Doc = LazyLock<Vec<Block>>;
macro_rules! document {
    ($name:literal) => {
        LazyLock::new(|| {
            markdown(include_str!(concat!(
                "../../../kazoku-website/legal/",
                $name,
                ".md"
            )))
        })
    };
}
static TERMS: [Doc; 2] = [document!("terms.en"), document!("terms.id")];
static PRIVACY: [Doc; 2] = [document!("privacy.en"), document!("privacy.id")];

fn variants() -> [(Variant, &'static str); 3] {
    [
        (
            Variant::Minimal,
            t(
                "Only the mods you need. Light enough for PCs with little RAM.",
                "Hanya mod yang diperlukan. Ringan untuk PC dengan RAM kecil.",
            ),
        ),
        (
            Variant::Regular,
            t(
                "Adds optional mods for looks and convenience.",
                "Lengkap dengan mod opsional untuk tampilan dan kenyamanan.",
            ),
        ),
        (
            Variant::HighEnd,
            t(
                "The full visual experience. For 16 GB of RAM and a dedicated graphics card.",
                "Tampilan paling lengkap. Untuk RAM 16 GB dan kartu grafis khusus.",
            ),
        ),
    ]
}

impl Launcher {
    pub(super) fn popup_layer(&self, window: &Window, cx: &mut Ui) -> Option<AnyElement> {
        let depth = self.popups.len();
        let popup = self.popups.last()?;
        let (width, content) = match popup {
            Popup::Agree => (560., self.agree_popup(cx)),
            Popup::Read(document) => (700., self.document_popup(*document)),
            Popup::Account => (420., self.account_popup(cx)),
            Popup::Chooser => (800., self.chooser_popup(cx)),
            Popup::Profile(tab) => (720., self.profile_popup(*tab, cx)),
            Popup::Settings => (620., self.settings_popup(cx)),
            Popup::Update => (580., self.update_popup(cx)),
            Popup::Notes(note) => (580., self.notes_popup(note)),
            Popup::Problem(problem) => (500., self.problem_popup(problem, cx)),
            Popup::Crash(found) => (640., self.crash_popup(found, cx)),
            Popup::Upload => (500., self.upload_popup(cx)),
        };
        let closable = !matches!(popup, Popup::Agree);
        let room = window.viewport_size();
        let body = div()
            .relative()
            .flex()
            .flex_col()
            .w(px(width).min(room.width - px(32.)))
            .max_h(room.height - px(TITLEBAR + 40.))
            .rounded(px(14.))
            .border_1()
            .border_color(rgb(palette().border))
            .bg(rgb(palette().surface))
            .shadow_2xl()
            .overflow_hidden()
            .occlude()
            .child(
                div()
                    .id(("popup-scroll", depth))
                    .overflow_y_scroll()
                    .track_scroll(&self.popup_scroll)
                    .p(px(24.))
                    .child(content),
            )
            .children(scrollbar(&self.popup_scroll))
            .when(closable, |d| {
                d.child(
                    icon_button("popup-close", "close")
                        .absolute()
                        .top(px(10.))
                        .right(px(10.))
                        .size(px(32.))
                        .on_click(cx.listener(|ui, _, _, cx| ui.close_popup(cx))),
                )
            });
        Some(
            div()
                .id("popup-shield")
                .absolute()
                .inset_0()
                .pt(px(TITLEBAR))
                .flex()
                .items_center()
                .justify_center()
                .bg(rgba(0x0a070dc0))
                .occlude()
                .when(closable, |d| {
                    d.on_click(cx.listener(|ui, _, _, cx| ui.close_popup(cx)))
                })
                .child(body)
                .with_animation(
                    ("popup", depth),
                    Animation::new(FAST).with_easing(ease_out_quint()),
                    |layer, t| layer.opacity(t),
                )
                .into_any_element(),
        )
    }

    fn document_popup(&self, document: Document) -> Div {
        self.blocks(
            "document",
            match document {
                Document::Terms => &TERMS[usize::from(indonesian())],
                Document::Privacy => &PRIVACY[usize::from(indonesian())],
            },
        )
    }
    fn document_links(&self, cx: &mut Ui) -> Div {
        let link = |id: &'static str, name: &'static str, document, cx: &mut Ui| {
            row()
                .id(id)
                .cursor_pointer()
                .hover(|d| d.opacity(0.8))
                .child(label(name, 13., palette().accent_hover).underline())
                .on_click(cx.listener(move |ui, _, w, cx| ui.open(Popup::Read(document), w, cx)))
        };
        row()
            .gap_4()
            .child(link(
                "read-terms",
                t("Terms of Service", "Ketentuan Layanan"),
                Document::Terms,
                cx,
            ))
            .child(link(
                "read-privacy",
                t("Privacy Policy", "Kebijakan Privasi"),
                Document::Privacy,
                cx,
            ))
    }

    fn language_picker(&self, cx: &mut Ui) -> Div {
        self.segments(
            "language",
            Lang::ALL.map(|lang| (lang, lang.name().into())),
            self.prefs.language,
            |ui, lang, _, cx| ui.set_language(lang, cx),
            cx,
        )
    }

    fn agree_popup(&self, cx: &mut Ui) -> Div {
        col()
            .gap_4()
            .child(row().child(self.language_picker(cx)))
            .child(title(t("Before you start", "Sebelum mulai"), 26.))
            .child(label(
                t("By continuing, you agree to Kazoku's Terms of Service and Privacy Policy. In short:", "Dengan melanjutkan, Anda menyetujui Ketentuan Layanan dan Kebijakan Privasi Kazoku. Ringkasnya:"),
                14.,
                color(0xdccfdb, 0x463940),
            ))
            .children(
                [
                    t("Cheats and X-ray are banned, including X-ray mods, shaders, and resource packs.", "Cheat dan X-ray dilarang, termasuk mod, shader, dan resource pack-nya."),
                    t("Your Microsoft sign-in is saved on your computer, not on Kazoku's server.", "Login Microsoft disimpan di komputer Anda, bukan di server Kazoku."),
                    t("Logs are only uploaded when you press the button.", "Log hanya diunggah kalau Anda menekan tombolnya."),
                    t("Kazoku is not affiliated with Mojang or Microsoft.", "Kazoku tidak berafiliasi dengan Mojang atau Microsoft."),
                ]
                .map(|text| {
                    row()
                        .gap_3()
                        .child(icon("check", 16., palette().accent))
                        .child(label(text, 14., palette().text).flex_1().min_w_0())
                }),
            )
            .child(self.document_links(cx))
            .child(
                row()
                    .justify_end()
                    .pt_2()
                    .child(
                        button("disagree", t("Close launcher", "Tutup launcher"), Tone::Plain)
                            .on_click(cx.listener(|_, _, _, cx| cx.quit())),
                    )
                    .child(
                        button("agree", t("I agree", "Saya setuju"), Tone::Primary).on_click(cx.listener(
                            |ui, _, _, cx| {
                                ui.prefs.terms = crate::TERMS;
                                ui.save_prefs();
                                ui.popups.retain(|p| !matches!(p, Popup::Agree));
                                cx.notify()
                            },
                        )),
                    ),
            )
    }

    fn account_popup(&self, cx: &mut Ui) -> Div {
        let current = self.game.as_ref().map(|game| {
            row()
                .p_3()
                .gap_3()
                .rounded(px(10.))
                .bg(rgb(palette().background))
                .child(artwork("avatar.png").size(px(40.)).rounded_full())
                .child(
                    col()
                        .gap_0()
                        .flex_1()
                        .min_w_0()
                        .child(strong(game.name.clone(), 15.))
                        .child(label(
                            if game.microsoft {
                                t("Microsoft account", "Akun Microsoft")
                            } else {
                                t("Offline name", "Nama offline")
                            },
                            12.,
                            palette().muted,
                        )),
                )
                .child(
                    button("sign-out", t("Sign out", "Keluar"), Tone::Plain)
                        .on_click(cx.listener(|ui, _, _, cx| ui.sign_out(cx))),
                )
        });
        let waiting = self.busy == Some(Action::Microsoft);
        let microsoft = if waiting {
            col()
                .gap_3()
                .child(label(
                    t(
                        "Continue signing in in the browser window that opened.",
                        "Lanjutkan login di browser yang terbuka.",
                    ),
                    14.,
                    palette().text,
                ))
                .child(
                    button("ms-cancel", t("Cancel", "Batalkan"), Tone::Plain)
                        .on_click(cx.listener(|ui, _, w, cx| ui.act(Action::Pause, w, cx))),
                )
        } else if self.busy.is_some() {
            col().child(unavailable(if self.playing {
                t(
                    "Close Minecraft first to sign in with Microsoft",
                    "Tutup Minecraft dulu untuk masuk Microsoft",
                )
            } else {
                t(
                    "You can sign in with Microsoft after the download",
                    "Masuk Microsoft bisa setelah unduhan selesai",
                )
            }))
        } else {
            col().child(
                button(
                    "ms",
                    t("Sign in with Microsoft", "Masuk dengan Microsoft"),
                    Tone::Primary,
                )
                .h(px(42.))
                .on_click(cx.listener(|ui, _, w, cx| ui.act(Action::Microsoft, w, cx))),
            )
        };
        let hint = Some(self.message.clone())
            .filter(|text| text == crate::account::name_rule())
            .map(|text| label(text, 13., color(0xff9d8f, 0xa42823)));
        col()
            .gap_4()
            .child(title(t("Minecraft account", "Akun Minecraft"), 24.))
            .children(current)
            .child(microsoft)
            .child(
                row()
                    .gap_3()
                    .child(rule().flex_1())
                    .child(label(t("or", "atau"), 13., palette().muted))
                    .child(rule().flex_1()),
            )
            .child(
                col()
                    .child(strong(t("Play with an offline name", "Main dengan nama offline"), 14.))
                    .child(
                        row()
                            .child(div().flex_1().child(self.fields.name.clone()))
                            .child(
                                button("offline", t("Use name", "Pakai nama"), Tone::Plain)
                                    .h(px(38.))
                                    .on_click(cx.listener(|ui, _, _, cx| ui.use_offline(cx))),
                            ),
                    )
                    .children(hint)
                    .child(label(
                        t("3 to 16 letters, numbers, or underscores. A password on the server protects this name.", "3 sampai 16 huruf, angka, atau garis bawah. Nama ini dijaga dengan password di server."),
                        13.,
                        palette().muted,
                    )),
            )
    }

    /// Pilihan modpack sebelum unduhan pertama.
    fn chooser_popup(&self, cx: &mut Ui) -> Div {
        let mut choices = div().flex().gap_3();
        // Bila hanya satu yang terbit, itulah yang disorot.
        let only = self.offers.as_ref().is_some_and(|list| list.len() == 1);
        for (index, (variant, about)) in variants().into_iter().enumerate() {
            let offer = self.offer(variant);
            let missing = matches!(offer, Some(None));
            let detail = match offer {
                Some(Some(offer)) => {
                    tr!(
                        "Version {} · {}",
                        "Versi {} · {}",
                        offer.version,
                        view::size(offer.size_bytes)
                    )
                }
                _ => String::new(),
            };
            let suggested = !missing && (only || self.recommended == variant);
            choices = choices.child(
                col()
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .p_4()
                    .rounded(px(12.))
                    .border_1()
                    .border_color(rgb(if suggested {
                        palette().accent
                    } else {
                        palette().border
                    }))
                    .bg(rgb(palette().background))
                    .child(
                        row()
                            .justify_between()
                            .child(title(variant.title(), 19.))
                            .when(suggested && !only, |d| {
                                d.child(chip(
                                    t("Recommended", "Disarankan"),
                                    palette().accent_hover,
                                ))
                            }),
                    )
                    .child(label(about, 13., palette().muted).flex_1())
                    .child(label(detail, 12., palette().muted).h(px(18.)))
                    .child(if missing {
                        unavailable(t("Not released", "Belum terbit")).into_any_element()
                    } else {
                        button(
                            ("pick", index),
                            t("Download", "Unduh"),
                            if suggested {
                                Tone::Primary
                            } else {
                                Tone::Plain
                            },
                        )
                        .on_click(cx.listener(move |ui, _, _, cx| {
                            ui.popups.retain(|p| !matches!(p, Popup::Chooser));
                            ui.choose(variant, cx);
                            ui.begin(Action::Install, cx)
                        }))
                        .into_any_element()
                    }),
            );
        }
        let memory = self
            .memory
            .map(|bytes| {
                tr!(
                    "This computer has {} GB of RAM. ",
                    "RAM komputer ini {} GB. ",
                    bytes.div_ceil(1 << 30)
                )
            })
            .unwrap_or_default();
        col()
            .gap_4()
            .child(
                col()
                    .gap_1()
                    .child(title(t("Choose a modpack version", "Pilih versi modpack"), 24.))
                    .child(label(
                        tr!("{memory}They all join the same server, and you can switch at any time.", "{memory}Semuanya masuk ke server yang sama, dan bisa diganti kapan saja."),
                        14.,
                        palette().muted,
                    )),
            )
            .child(choices)
            .child(label(
                t("The first download also sets up Java and Minecraft, about 1 GB.", "Unduhan pertama juga menyiapkan Java dan Minecraft, sekitar 1 GB."),
                13.,
                palette().muted,
            ))
    }

    fn lookup(&self, state: &Load<crate::check::Check>) -> String {
        match state {
            Load::Idle => t("Not checked today.", "Belum diperiksa hari ini.").into(),
            Load::Busy => t("Checking…", "Memeriksa…").into(),
            Load::Failed(error) => error.clone(),
            Load::Done(found) => found.summary.clone(),
        }
    }

    fn settings_popup(&self, cx: &mut Ui) -> Div {
        let minimize = self.prefs.minimize;
        let newer = matches!(&self.launcher_check, Load::Done(found) if found.newer.is_some());
        let updates = card()
            .gap_3()
            .child(
                setting(
                    concat!("ZokuLauncher ", env!("CARGO_PKG_VERSION")),
                    self.lookup(&self.launcher_check),
                )
                .when(newer, |d| {
                    d.child(self.upgrade_button("settings-upgrade", cx))
                }),
            )
            .child(rule())
            .child(setting(
                "Modpack",
                format!(
                    "{} {}",
                    self.lookup(&self.modpack_check),
                    t(
                        "Download the latest modpack before playing.",
                        "Unduh modpack terbaru sebelum bermain."
                    )
                ),
            ))
            .child(
                row().child(
                    button("check-now", t("Check now", "Cek sekarang"), Tone::Plain)
                        .on_click(cx.listener(|ui, _, _, cx| ui.check_updates(cx))),
                ),
            );
        col()
            .gap_4()
            .child(title(t("Launcher settings", "Pengaturan launcher"), 24.))
            .child(
                setting(t("Appearance", "Tampilan"), t("Color theme", "Tema warna")).child(
                    self.segments(
                        "theme",
                        [
                            (Theme::Dark, t("Dark", "Gelap").into()),
                            (Theme::Light, t("Light", "Terang").into()),
                        ],
                        self.prefs.theme,
                        |ui, theme, window, cx| {
                            if ui.prefs.theme != theme {
                                ui.prefs.theme = theme;
                                crate::theme::set(theme);
                                ui.save_prefs();
                                window.refresh();
                                cx.notify();
                            }
                        },
                        cx,
                    ),
                ),
            )
            .child(updates)
            .child(
                setting(
                    t(
                        "Minimize the launcher while playing",
                        "Kecilkan launcher saat bermain",
                    ),
                    t(
                        "The launcher comes back after Minecraft closes.",
                        "Launcher muncul lagi setelah Minecraft ditutup.",
                    ),
                )
                .child(switch("minimize", minimize).on_click(cx.listener(
                    move |ui, _, _, cx| {
                        ui.prefs.minimize = !minimize;
                        ui.save_prefs();
                        cx.notify()
                    },
                ))),
            )
            .child(
                setting(
                    t(
                        "Memory, Java, and game window",
                        "Memori, Java, dan jendela game",
                    ),
                    t(
                        "Set separately for each profile.",
                        "Diatur terpisah untuk tiap profil.",
                    ),
                )
                .child(
                    button(
                        "to-profile",
                        t("Profile settings", "Pengaturan profil"),
                        Tone::Plain,
                    )
                    .on_click(cx.listener(|ui, _, w, cx| {
                        ui.close_popup(cx);
                        ui.open(Popup::Profile(ProfileTab::Memory), w, cx)
                    })),
                ),
            )
            .child(
                setting(
                    t("Language", "Bahasa"),
                    t("Changes right away.", "Langsung berganti."),
                )
                .child(self.language_picker(cx)),
            )
            .child(rule())
            .child(self.document_links(cx))
    }

    fn upgrade_button(&self, id: &'static str, cx: &mut Ui) -> AnyElement {
        if self.playing {
            return unavailable(t("Close the game first", "Tutup game dulu")).into_any_element();
        }
        if self.busy.is_some() && self.busy != Some(Action::Upgrade) {
            return unavailable(t("Wait for the download", "Tunggu unduhan selesai"))
                .into_any_element();
        }
        button(id, t("Update now", "Perbarui sekarang"), Tone::Primary)
            .on_click(cx.listener(|ui, _, w, cx| {
                // Kemajuannya ditampilkan di popup pembaruan.
                ui.popups.clear();
                ui.popups.push(Popup::Update);
                ui.act(Action::Upgrade, w, cx)
            }))
            .into_any_element()
    }

    fn note(&self, note: &Note) -> Div {
        col()
            .gap_1()
            .child(
                row()
                    .child(strong(note.title.clone(), 14.).flex_1().min_w_0())
                    .child(label(note.version.clone(), 12., palette().muted)),
            )
            .child(self.blocks("note", &markdown(&note.body)))
    }

    fn update_popup(&self, cx: &mut Ui) -> Div {
        let running = self.busy == Some(Action::Upgrade);
        let mut page = col().gap_4();
        let launcher = match &self.launcher_check {
            Load::Done(found) => found.newer.as_ref(),
            _ => None,
        };
        if let Some(version) = launcher {
            let notes = crate::check::notes_for(&self.notes, None);
            page = page
                .child(
                    col()
                        .gap_1()
                        .child(title(tr!("ZokuLauncher {version} is out", "ZokuLauncher {version} sudah ada"), 24.))
                        .child(label(
                            if crate::update::managed_by_deb() {
                                crate::update::deb_update_hint().to_owned()
                            } else { tr!(
                                "You have version {}. The update installs by itself, then the launcher reopens.",
                                "Anda memakai versi {}. Pembaruan dipasang otomatis, lalu launcher terbuka lagi.",
                                env!("CARGO_PKG_VERSION")
                            ) },
                            14.,
                            palette().muted,
                        )),
                )
                .children(notes.iter().map(|note| self.note(note)));
        }
        let modpack = match &self.modpack_check {
            Load::Done(found) => found.newer.as_ref(),
            _ => None,
        };
        if let Some(version) = modpack.filter(|_| !running) {
            let notes = crate::check::notes_for(&self.notes, Some(self.variant));
            let heading = tr!(
                "Modpack {} {version} is out",
                "Modpack {} {version} sudah ada",
                self.variant.title()
            );
            page = page
                .when(launcher.is_some(), |d| d.child(rule()))
                .child(
                    col()
                        .gap_1()
                        .child(title(heading, if launcher.is_some() { 18. } else { 24. }))
                        .child(label(
                            t("Only changed files are downloaded. Your settings and worlds stay as they are.", "Hanya berkas yang berubah yang diunduh. Setelan dan dunia Anda tetap."),
                            14.,
                            palette().muted,
                        )),
                )
                .children(notes.iter().take(1).map(|note| self.note(note)));
        }
        if running {
            let done = view::progress(&self.message).unwrap_or(0.);
            return page
                .child(
                    div()
                        .h(px(8.))
                        .rounded_full()
                        .bg(rgb(palette().background))
                        .child(
                            div()
                                .h_full()
                                .w(relative(done))
                                .rounded_full()
                                .bg(rgb(palette().accent)),
                        ),
                )
                .child(
                    row()
                        .justify_between()
                        .child(label(self.message.clone(), 13., palette().text))
                        .child(
                            button("upgrade-stop", t("Cancel", "Batalkan"), Tone::Plain)
                                .on_click(cx.listener(|ui, _, w, cx| ui.act(Action::Pause, w, cx))),
                        ),
                );
        }
        let mut actions = row().justify_end().child(
            button("update-later", t("Later", "Nanti"), Tone::Plain)
                .on_click(cx.listener(|ui, _, _, cx| ui.close_popup(cx))),
        );
        if launcher.is_some() {
            actions = actions.child(self.upgrade_button("upgrade", cx));
        }
        if modpack.is_some() {
            actions = actions.child(
                button(
                    "update-pack",
                    t("Update modpack", "Perbarui modpack"),
                    Tone::Primary,
                )
                .on_click(cx.listener(|ui, _, w, cx| {
                    ui.close_popup(cx);
                    ui.act(Action::Install, w, cx)
                })),
            );
        }
        page.child(actions)
    }

    fn notes_popup(&self, note: &Note) -> Div {
        let kind = if note.launcher {
            "ZokuLauncher".to_owned()
        } else {
            let name = Variant::parse(&note.target).map_or("", Variant::title);
            format!("Modpack {name}")
        };
        col()
            .gap_3()
            .child(label(
                format!("{kind} {} · {}", note.version, view::short_date(&note.date)),
                13.,
                palette().accent_hover,
            ))
            .child(title(note.title.clone(), 24.).pr_6())
            .child(self.blocks("note", &markdown(&note.body)))
    }

    fn problem_popup(&self, problem: &Problem, cx: &mut Ui) -> Div {
        let report = problem.report();
        let mut actions = row().justify_end().flex_wrap().child(
            button(
                "problem-copy",
                t("Copy details", "Salin rincian"),
                Tone::Plain,
            )
            .on_click(cx.listener(move |ui, _, _, cx| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(report.clone()));
                ui.message = t("Details copied", "Rincian disalin").into();
                cx.notify()
            })),
        );
        if let Some((name, url)) = problem.link {
            actions = actions.child(
                button("problem-link", name, Tone::Primary)
                    .on_click(cx.listener(move |ui, _, _, cx| ui.open_link(url, cx))),
            );
        } else {
            actions = actions.child(
                button("problem-close", t("Got it", "Mengerti"), Tone::Primary)
                    .on_click(cx.listener(|ui, _, _, cx| ui.close_popup(cx))),
            );
        }
        col()
            .gap_3()
            .child(
                row()
                    .gap_3()
                    .pr_6()
                    .child(icon("warning", 24., palette().accent))
                    .child(title(problem.title.clone(), 21.).flex_1().min_w_0()),
            )
            .child(label(
                problem.detail.clone(),
                14.,
                color(0xdccfdb, 0x463940),
            ))
            .when(!problem.technical.is_empty(), |d| {
                d.child(
                    label(problem.technical.clone(), 12., palette().muted)
                        .p_3()
                        .rounded(px(8.))
                        .bg(rgb(palette().background))
                        .font_family(MONO),
                )
            })
            .child(actions.pt_2())
    }

    /// Penjelasan saat Minecraft berhenti dengan galat.
    fn crash_popup(&self, crash: &Crash, cx: &mut Ui) -> Div {
        let mut page = col()
            .gap_3()
            .child(
                row()
                    .gap_3()
                    .pr_6()
                    .child(icon("warning", 24., palette().danger))
                    .child(title(t("Minecraft stopped", "Minecraft berhenti"), 24.)),
            )
            .child(strong(crash.cause.clone(), 15.))
            .child(label(crash.advice.clone(), 14., color(0xdccfdb, 0x463940)));
        if !crash.suspects.is_empty() {
            page = page.child(label(
                tr!(
                    "Mods mentioned: {}",
                    "Mod yang disebut: {}",
                    crash.suspects.join(", ")
                ),
                13.,
                palette().accent_hover,
            ));
        }
        if !crash.excerpt.is_empty() {
            let mut excerpt = div()
                .id("crash-excerpt")
                .max_h(px(170.))
                .overflow_y_scroll()
                .p_3()
                .rounded(px(9.))
                .bg(rgb(color(0x0f0c13, 0xf3ede7)))
                .font_family(MONO);
            for line in &crash.excerpt {
                excerpt = excerpt.child(label(line.clone(), 12., super::log::tone(line)));
            }
            page = page.child(excerpt);
        }
        let mut actions = row().justify_end().flex_wrap().pt_2();
        if self.offer_disable {
            actions = actions.child(
                button(
                    "crash-disable",
                    t("Turn off extra mods", "Matikan mod tambahan"),
                    Tone::Plain,
                )
                .on_click(cx.listener(|ui, _, _, cx| ui.disable_extras(cx))),
            );
        }
        page.child(
            actions
                .child(
                    button("crash-log", t("View log", "Lihat log"), Tone::Plain).on_click(
                        cx.listener(|ui, _, _, cx| {
                            ui.popups.clear();
                            ui.go(Page::Log, cx)
                        }),
                    ),
                )
                .child(
                    button("crash-share", t("Share log", "Bagikan log"), Tone::Primary).on_click(
                        cx.listener(|ui, _, w, cx| {
                            ui.upload = Load::Idle;
                            ui.open(Popup::Upload, w, cx)
                        }),
                    ),
                ),
        )
    }

    fn upload_popup(&self, cx: &mut Ui) -> Div {
        let page = col()
            .gap_4()
            .child(title(t("Share log", "Bagikan log"), 24.));
        match &self.upload {
            Load::Done(url) => {
                let (copy, open) = (url.clone(), url.clone());
                page.child(label(
                    t("The link is copied. Paste it in Discord or send it to an admin.", "Tautannya sudah disalin. Tempelkan di Discord atau kirim ke admin."),
                    14.,
                    color(0xdccfdb, 0x463940),
                ))
                .child(
                    label(url.clone(), 15., palette().accent_hover)
                        .p_3()
                        .rounded(px(8.))
                        .bg(rgb(palette().background))
                        .font_family(MONO),
                )
                .child(
                    row()
                        .justify_end()
                        .child(
                            button("upload-open", t("Open", "Buka"), Tone::Plain).on_click(
                                cx.listener(move |ui, _, _, cx| ui.open_link(&open, cx)),
                            ),
                        )
                        .child(
                            button("upload-copy", t("Copy again", "Salin lagi"), Tone::Primary).on_click(
                                cx.listener(move |_, _, _, cx| {
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                        copy.clone(),
                                    ))
                                }),
                            ),
                        ),
                )
            }
            Load::Busy => page.child(label(t("Uploading to mclo.gs…", "Mengunggah ke mclo.gs…"), 14., color(0xdccfdb, 0x463940))),
            state => page
                .child(label(
                    t("The log is uploaded to mclo.gs, where anyone with the link can read it. Account tokens and your user folder name are removed first.", "Log diunggah ke mclo.gs dan bisa dibaca siapa pun yang punya tautannya. Token akun dan nama folder pengguna Anda dihapus dulu."),
                    14.,
                    color(0xdccfdb, 0x463940),
                ))
                .when_some(
                    match state {
                        Load::Failed(error) => Some(error.clone()),
                        _ => None,
                    },
                    |d, error| d.child(label(error, 13., color(0xff9d8f, 0xa42823))),
                )
                .child(
                    row()
                        .justify_end()
                        .child(
                            button("upload-cancel", t("Cancel", "Batal"), Tone::Plain)
                                .on_click(cx.listener(|ui, _, _, cx| ui.close_popup(cx))),
                        )
                        .child(
                            button("upload-go", t("Upload", "Unggah"), Tone::Primary)
                                .on_click(cx.listener(|ui, _, _, cx| ui.upload_log(cx))),
                        ),
                ),
        }
    }
}
