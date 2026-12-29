//! Semua popup selain pengaturan profil.
use super::{profile::setting, *};
use crate::{
    Document,
    check::Note,
    crash::Crash,
    markup::{Block, markdown},
    problem::Problem,
};
use std::sync::LazyLock;

static TERMS: LazyLock<Vec<Block>> =
    LazyLock::new(|| markdown(include_str!("../../../kazoku-website/legal/ketentuan.md")));
static PRIVACY: LazyLock<Vec<Block>> =
    LazyLock::new(|| markdown(include_str!("../../../kazoku-website/legal/privasi.md")));

const VARIANTS: [(Variant, &str); 3] = [
    (
        Variant::Minimal,
        "Hanya mod yang diperlukan. Ringan untuk PC dengan RAM kecil.",
    ),
    (
        Variant::Regular,
        "Lengkap dengan mod opsional untuk tampilan dan kenyamanan.",
    ),
    (
        Variant::HighEnd,
        "Tampilan paling lengkap. Untuk RAM 16 GB dan kartu grafis khusus.",
    ),
];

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
            .border_color(rgb(RULE))
            .bg(rgb(BOARD))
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
                Document::Terms => &TERMS,
                Document::Privacy => &PRIVACY,
            },
        )
    }
    fn document_links(&self, cx: &mut Ui) -> Div {
        let link = |id: &'static str, name: &'static str, document, cx: &mut Ui| {
            row()
                .id(id)
                .cursor_pointer()
                .hover(|d| d.opacity(0.8))
                .child(label(name, 13., LANTERN_HOT).underline())
                .on_click(cx.listener(move |ui, _, w, cx| ui.open(Popup::Read(document), w, cx)))
        };
        row()
            .gap_4()
            .child(link("read-terms", "Ketentuan Layanan", Document::Terms, cx))
            .child(link(
                "read-privacy",
                "Kebijakan Privasi",
                Document::Privacy,
                cx,
            ))
    }

    fn agree_popup(&self, cx: &mut Ui) -> Div {
        col()
            .gap_4()
            .child(title("Sebelum mulai", 26.))
            .child(label(
                "Dengan melanjutkan, Anda menyetujui Ketentuan Layanan dan Kebijakan Privasi Kazoku. Ringkasnya:",
                14.,
                0xdccfdb,
            ))
            .children(
                [
                    "Cheat dan X-ray dilarang, termasuk mod, shader, dan resource pack-nya.",
                    "Login Microsoft disimpan di komputer Anda, bukan di server Kazoku.",
                    "Log hanya diunggah kalau Anda menekan tombolnya.",
                    "Kazoku tidak berafiliasi dengan Mojang atau Microsoft.",
                ]
                .map(|text| {
                    row()
                        .gap_3()
                        .child(icon("check", 16., LANTERN))
                        .child(label(text, 14., TEXT).flex_1().min_w_0())
                }),
            )
            .child(self.document_links(cx))
            .child(
                row()
                    .justify_end()
                    .pt_2()
                    .child(
                        button("disagree", "Tutup launcher", Tone::Plain)
                            .on_click(cx.listener(|_, _, _, cx| cx.quit())),
                    )
                    .child(
                        button("agree", "Saya setuju", Tone::Primary).on_click(cx.listener(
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
                .bg(rgb(NIGHT))
                .child(artwork("avatar.png").size(px(40.)).rounded_full())
                .child(
                    col()
                        .gap_0()
                        .flex_1()
                        .min_w_0()
                        .child(strong(game.name.clone(), 15.))
                        .child(label(
                            if game.microsoft {
                                "Akun Microsoft"
                            } else {
                                "Nama offline"
                            },
                            12.,
                            MUTED,
                        )),
                )
                .child(
                    button("sign-out", "Keluar", Tone::Plain)
                        .on_click(cx.listener(|ui, _, _, cx| ui.sign_out(cx))),
                )
        });
        let waiting = self.busy == Some(Action::Microsoft);
        let microsoft = if waiting {
            col()
                .gap_3()
                .child(label("Lanjutkan login di browser yang terbuka.", 14., TEXT))
                .child(
                    button("ms-cancel", "Batalkan", Tone::Plain)
                        .on_click(cx.listener(|ui, _, w, cx| ui.act(Action::Pause, w, cx))),
                )
        } else if self.busy.is_some() {
            col().child(unavailable(if self.playing {
                "Tutup Minecraft dulu untuk masuk Microsoft"
            } else {
                "Masuk Microsoft bisa setelah unduhan selesai"
            }))
        } else {
            col().child(
                button("ms", "Masuk dengan Microsoft", Tone::Primary)
                    .h(px(42.))
                    .on_click(cx.listener(|ui, _, w, cx| ui.act(Action::Microsoft, w, cx))),
            )
        };
        let hint = Some(self.message.clone())
            .filter(|text| text.starts_with("Nama harus"))
            .map(|text| label(text, 13., 0xff9d8f));
        col()
            .gap_4()
            .child(title("Akun Minecraft", 24.))
            .children(current)
            .child(microsoft)
            .child(
                row()
                    .gap_3()
                    .child(rule().flex_1())
                    .child(label("atau", 13., MUTED))
                    .child(rule().flex_1()),
            )
            .child(
                col()
                    .child(strong("Main dengan nama offline", 14.))
                    .child(
                        row()
                            .child(div().flex_1().child(self.fields.name.clone()))
                            .child(
                                button("offline", "Pakai nama", Tone::Plain)
                                    .h(px(38.))
                                    .on_click(cx.listener(|ui, _, _, cx| ui.use_offline(cx))),
                            ),
                    )
                    .children(hint)
                    .child(label(
                        "3 sampai 16 huruf, angka, atau garis bawah. Nama ini dijaga dengan password di server.",
                        13.,
                        MUTED,
                    )),
            )
    }

    /// Pilihan modpack sebelum unduhan pertama.
    fn chooser_popup(&self, cx: &mut Ui) -> Div {
        let mut choices = div().flex().gap_3();
        // Bila hanya satu yang terbit, itulah yang disorot.
        let only = self.offers.as_ref().is_some_and(|list| list.len() == 1);
        for (index, (variant, about)) in VARIANTS.into_iter().enumerate() {
            let offer = self.offer(variant);
            let missing = matches!(offer, Some(None));
            let detail = match offer {
                Some(Some(offer)) => {
                    format!("Versi {} · {}", offer.version, view::size(offer.size_bytes))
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
                    .border_color(rgb(if suggested { LANTERN } else { RULE }))
                    .bg(rgb(NIGHT))
                    .child(
                        row()
                            .justify_between()
                            .child(title(variant.title(), 19.))
                            .when(suggested && !only, |d| {
                                d.child(chip("Disarankan", LANTERN_HOT))
                            }),
                    )
                    .child(label(about, 13., MUTED).flex_1())
                    .child(label(detail, 12., MUTED).h(px(18.)))
                    .child(if missing {
                        unavailable("Belum terbit").into_any_element()
                    } else {
                        button(
                            ("pick", index),
                            "Unduh",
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
            .map(|bytes| format!("RAM komputer ini {} GB. ", bytes.div_ceil(1 << 30)))
            .unwrap_or_default();
        col()
            .gap_4()
            .child(
                col()
                    .gap_1()
                    .child(title("Pilih versi modpack", 24.))
                    .child(label(
                        format!("{memory}Semuanya masuk ke server yang sama, dan bisa diganti kapan saja."),
                        14.,
                        MUTED,
                    )),
            )
            .child(choices)
            .child(label(
                "Unduhan pertama juga menyiapkan Java dan Minecraft, sekitar 1 GB.",
                13.,
                MUTED,
            ))
    }

    fn lookup(&self, state: &Load<crate::check::Check>) -> String {
        match state {
            Load::Idle => "Belum diperiksa hari ini.".into(),
            Load::Busy => "Memeriksa…".into(),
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
                    "Versi baru dipasang saat Anda menekan UNDUH atau MAIN."
                ),
            ))
            .child(
                row().child(
                    button("check-now", "Cek sekarang", Tone::Plain)
                        .on_click(cx.listener(|ui, _, _, cx| ui.check_updates(cx))),
                ),
            );
        col()
            .gap_4()
            .child(title("Pengaturan launcher", 24.))
            .child(updates)
            .child(
                setting(
                    "Kecilkan launcher saat bermain",
                    "Launcher muncul lagi setelah Minecraft ditutup.",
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
                    "Memori, Java, dan jendela game",
                    "Diatur terpisah untuk tiap profil.",
                )
                .child(
                    button("to-profile", "Pengaturan profil", Tone::Plain).on_click(cx.listener(
                        |ui, _, w, cx| {
                            ui.close_popup(cx);
                            ui.open(Popup::Profile(ProfileTab::Memory), w, cx)
                        },
                    )),
                ),
            )
            .child(rule())
            .child(self.document_links(cx))
    }

    fn upgrade_button(&self, id: &'static str, cx: &mut Ui) -> AnyElement {
        if self.playing {
            return unavailable("Tutup game dulu").into_any_element();
        }
        if self.busy.is_some() && self.busy != Some(Action::Upgrade) {
            return unavailable("Tunggu unduhan selesai").into_any_element();
        }
        button(id, "Perbarui sekarang", Tone::Primary)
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
                    .child(label(note.version.clone(), 12., MUTED)),
            )
            .child(self.blocks("note", &markdown(&note.body)))
    }

    fn update_popup(&self, cx: &mut Ui) -> Div {
        let running = self.busy == Some(Action::Upgrade);
        let mut page = col().gap_4();
        let launcher = match &self.launcher_check {
            Load::Done(found) => found.newer.as_ref().map(|version| (version, &found.notes)),
            _ => None,
        };
        if let Some((version, notes)) = launcher {
            page = page
                .child(
                    col()
                        .gap_1()
                        .child(title(format!("ZokuLauncher {version} sudah ada"), 24.))
                        .child(label(
                            concat!(
                                "Anda memakai versi ",
                                env!("CARGO_PKG_VERSION"),
                                ". Pembaruan dipasang otomatis, lalu launcher terbuka lagi."
                            ),
                            14.,
                            MUTED,
                        )),
                )
                .children(notes.iter().map(|note| self.note(note)));
        }
        let modpack = match &self.modpack_check {
            Load::Done(found) => found.newer.as_ref().map(|version| (version, &found.notes)),
            _ => None,
        };
        if let Some((version, notes)) = modpack.filter(|_| !running) {
            let heading = format!("Modpack {} {version} sudah ada", self.variant.title());
            page = page
                .when(launcher.is_some(), |d| d.child(rule()))
                .child(
                    col()
                        .gap_1()
                        .child(title(heading, if launcher.is_some() { 18. } else { 24. }))
                        .child(label(
                            "Hanya berkas yang berubah yang diunduh. Setelan dan dunia Anda tetap.",
                            14.,
                            MUTED,
                        )),
                )
                .children(notes.iter().take(1).map(|note| self.note(note)));
        }
        if running {
            let done = view::progress(&self.message).unwrap_or(0.);
            return page
                .child(
                    div().h(px(8.)).rounded_full().bg(rgb(NIGHT)).child(
                        div()
                            .h_full()
                            .w(relative(done))
                            .rounded_full()
                            .bg(rgb(LANTERN)),
                    ),
                )
                .child(
                    row()
                        .justify_between()
                        .child(label(self.message.clone(), 13., TEXT))
                        .child(
                            button("upgrade-stop", "Batalkan", Tone::Plain)
                                .on_click(cx.listener(|ui, _, w, cx| ui.act(Action::Pause, w, cx))),
                        ),
                );
        }
        let mut actions = row().justify_end().child(
            button("update-later", "Nanti", Tone::Plain)
                .on_click(cx.listener(|ui, _, _, cx| ui.close_popup(cx))),
        );
        actions = if launcher.is_some() {
            actions.child(self.upgrade_button("upgrade", cx))
        } else {
            actions.child(
                button("update-pack", "Perbarui modpack", Tone::Primary).on_click(cx.listener(
                    |ui, _, w, cx| {
                        ui.close_popup(cx);
                        ui.act(Action::Install, w, cx)
                    },
                )),
            )
        };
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
                LANTERN_HOT,
            ))
            .child(title(note.title.clone(), 24.).pr_6())
            .child(self.blocks("note", &markdown(&note.body)))
    }

    fn problem_popup(&self, problem: &Problem, cx: &mut Ui) -> Div {
        let report = problem.report();
        let mut actions = row().justify_end().flex_wrap().child(
            button("problem-copy", "Salin rincian", Tone::Plain).on_click(cx.listener(
                move |ui, _, _, cx| {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(report.clone()));
                    ui.message = "Rincian disalin".into();
                    cx.notify()
                },
            )),
        );
        if let Some((name, url)) = problem.link {
            actions = actions.child(
                button("problem-link", name, Tone::Primary)
                    .on_click(cx.listener(move |ui, _, _, cx| ui.open_link(url, cx))),
            );
        } else {
            actions = actions.child(
                button("problem-close", "Mengerti", Tone::Primary)
                    .on_click(cx.listener(|ui, _, _, cx| ui.close_popup(cx))),
            );
        }
        col()
            .gap_3()
            .child(
                row()
                    .gap_3()
                    .pr_6()
                    .child(icon("warning", 24., LANTERN))
                    .child(title(problem.title.clone(), 21.).flex_1().min_w_0()),
            )
            .child(label(problem.detail.clone(), 14., 0xdccfdb))
            .when(!problem.technical.is_empty(), |d| {
                d.child(
                    label(problem.technical.clone(), 12., MUTED)
                        .p_3()
                        .rounded(px(8.))
                        .bg(rgb(NIGHT))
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
                    .child(icon("warning", 24., TORII))
                    .child(title("Minecraft berhenti", 24.)),
            )
            .child(strong(crash.cause.clone(), 15.))
            .child(label(crash.advice.clone(), 14., 0xdccfdb));
        if !crash.suspects.is_empty() {
            page = page.child(label(
                format!("Mod yang disebut: {}", crash.suspects.join(", ")),
                13.,
                LANTERN_HOT,
            ));
        }
        if !crash.excerpt.is_empty() {
            let mut excerpt = div()
                .id("crash-excerpt")
                .max_h(px(170.))
                .overflow_y_scroll()
                .p_3()
                .rounded(px(9.))
                .bg(rgb(0x0f0c13))
                .font_family(MONO);
            for line in &crash.excerpt {
                excerpt = excerpt.child(label(line.clone(), 12., super::log::tone(line)));
            }
            page = page.child(excerpt);
        }
        let mut actions = row().justify_end().flex_wrap().pt_2();
        if self.offer_disable {
            actions = actions.child(
                button("crash-disable", "Matikan mod tambahan", Tone::Plain)
                    .on_click(cx.listener(|ui, _, _, cx| ui.disable_extras(cx))),
            );
        }
        page.child(
            actions
                .child(
                    button("crash-log", "Lihat log", Tone::Plain).on_click(cx.listener(
                        |ui, _, _, cx| {
                            ui.popups.clear();
                            ui.go(Page::Log, cx)
                        },
                    )),
                )
                .child(
                    button("crash-share", "Bagikan log", Tone::Primary).on_click(cx.listener(
                        |ui, _, w, cx| {
                            ui.upload = Load::Idle;
                            ui.open(Popup::Upload, w, cx)
                        },
                    )),
                ),
        )
    }

    fn upload_popup(&self, cx: &mut Ui) -> Div {
        let page = col().gap_4().child(title("Bagikan log", 24.));
        match &self.upload {
            Load::Done(url) => {
                let (copy, open) = (url.clone(), url.clone());
                page.child(label(
                    "Tautannya sudah disalin. Tempelkan di Discord atau kirim ke admin.",
                    14.,
                    0xdccfdb,
                ))
                .child(
                    label(url.clone(), 15., LANTERN_HOT)
                        .p_3()
                        .rounded(px(8.))
                        .bg(rgb(NIGHT))
                        .font_family(MONO),
                )
                .child(
                    row()
                        .justify_end()
                        .child(
                            button("upload-open", "Buka", Tone::Plain).on_click(
                                cx.listener(move |ui, _, _, cx| ui.open_link(&open, cx)),
                            ),
                        )
                        .child(
                            button("upload-copy", "Salin lagi", Tone::Primary).on_click(
                                cx.listener(move |_, _, _, cx| {
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                        copy.clone(),
                                    ))
                                }),
                            ),
                        ),
                )
            }
            Load::Busy => page.child(label("Mengunggah ke mclo.gs…", 14., 0xdccfdb)),
            state => page
                .child(label(
                    "Log diunggah ke mclo.gs dan bisa dibaca siapa pun yang punya tautannya. Token akun dan nama folder pengguna Anda dihapus dulu.",
                    14.,
                    0xdccfdb,
                ))
                .when_some(
                    match state {
                        Load::Failed(error) => Some(error.clone()),
                        _ => None,
                    },
                    |d, error| d.child(label(error, 13., 0xff9d8f)),
                )
                .child(
                    row()
                        .justify_end()
                        .child(
                            button("upload-cancel", "Batal", Tone::Plain)
                                .on_click(cx.listener(|ui, _, _, cx| ui.close_popup(cx))),
                        )
                        .child(
                            button("upload-go", "Unggah", Tone::Primary)
                                .on_click(cx.listener(|ui, _, _, cx| ui.upload_log(cx))),
                        ),
                ),
        }
    }
}
