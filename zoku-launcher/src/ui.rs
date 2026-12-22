use super::*;
use gpui::{
    AssetSource, Div, FontWeight, ObjectFit, SharedString, StyledImage, img, linear_color_stop,
    linear_gradient, rgb, rgba, svg,
};
use std::borrow::Cow;

pub struct Assets;
fn artwork(path: &'static str) -> gpui::Img {
    img(gpui::ImageSource::Resource(gpui::Resource::Embedded(
        path.into(),
    )))
}
impl AssetSource for Assets {
    fn list(&self, _: &str) -> Result<Vec<SharedString>> {
        Ok(vec![])
    }
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let d = match path {
            "ember.png" => return Ok(Some(Cow::Borrowed(include_bytes!("../assets/ember.png")))),
            "avatar.png" => return Ok(Some(Cow::Borrowed(include_bytes!("../assets/avatar.png")))),
            "logo.png" => return Ok(Some(Cow::Borrowed(include_bytes!("../assets/logo.png")))),
            "home" => "M3 10L12 3L21 10V21H15V14H9V21H3Z",
            "server" => "M3 4H21V10H3Z M3 14H21V20H3Z M7 7H8 M7 17H8",
            "cube" => "M12 2L22 7V17L12 22L2 17V7Z M2 7L12 12L22 7 M12 12V22 M7 4.5L17 9.5",
            "news" => "M5 3H21V19Q21 21 19 21H5Q2 21 2 18V8H5Z M5 8V18 M9 8H17 M9 12H17 M9 16H14",
            "settings" => {
                "M3 6H7 M11 6H21 M3 12H14 M18 12H21 M3 18H6 M10 18H21 M7 4H11V8H7Z M14 10H18V14H14Z M6 16H10V20H6Z"
            }
            "plus" => "M12 4V20M4 12H20",
            "switch" => "M3 7H20L16 3 M21 17H4L8 21",
            "check" => "M4 12L10 18L20 6",
            "arrow" => "M4 12H20M14 6L20 12L14 18",
            "play" => "M6 3L21 12L6 21Z",
            "folder" => "M2 5H10L12 8H22V20H2Z",
            "refresh" => "M20 10A8 8 0 1 0 19 17M20 4V10H14",
            _ => return Ok(None),
        };
        Ok(Some(Cow::Owned(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path d="{d}" fill="{}" stroke="black" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"/></svg>"#,if path=="play"{"black"}else{"none"}).into_bytes())))
    }
}
const BG: u32 = 0x110d10;
const PANEL: u32 = 0x161215;
const CARD: u32 = 0x1d181c;
const LINE: u32 = 0x393237;
const TEXT: u32 = 0xfef4f8;
const DIM: u32 = 0xbcb2b8;
const ORANGE: u32 = 0xff7a00;
const AMBER: u32 = 0xffa726;
#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    Home,
    Servers,
    Mods,
    News,
    Settings,
}
const PAGES: [(Page, &str, &str, &str); 5] = [
    (Page::Home, "home", "Beranda", "Beranda Launcher"),
    (Page::Servers, "server", "Server & Realm", "Server & Realm"),
    (Page::Mods, "cube", "Modpack", "Modpack & Add-ons"),
    (Page::News, "news", "Berita & Patch", "Berita & Patch Notes"),
    (Page::Settings, "settings", "Pengaturan", "Pengaturan"),
];
fn row() -> Div {
    div().flex().items_center().gap_2()
}
fn col() -> Div {
    div().flex().flex_col().gap_2()
}
fn label(s: impl Into<SharedString>, size: f32, color: u32) -> Div {
    div()
        .text_size(px(size))
        .text_color(rgb(color))
        .child(s.into())
}
fn strong(s: impl Into<SharedString>, size: f32) -> Div {
    label(s, size, TEXT).font_weight(FontWeight::BOLD)
}
fn icon(name: &'static str, color: u32) -> impl IntoElement {
    svg()
        .path(name)
        .size(px(19.))
        .flex_shrink_0()
        .text_color(rgb(color))
}
fn card() -> Div {
    col()
        .rounded(px(14.))
        .border_1()
        .border_color(rgb(LINE))
        .bg(rgb(CARD))
        .p_4()
}
fn badge(s: impl Into<SharedString>, color: u32) -> Div {
    label(s, 12., color)
        .font_weight(FontWeight::SEMIBOLD)
        .rounded_full()
        .bg(rgba(0x110d10dc))
        .border_1()
        .border_color(rgba(0xffffff26))
        .px_3()
        .py_1()
}
fn button(
    id: &'static str,
    name: &'static str,
    a: Action,
    cx: &mut Context<Launcher>,
) -> impl IntoElement {
    row()
        .id(id)
        .px_4()
        .h(px(37.))
        .rounded(px(9.))
        .bg(rgb(0x30292e))
        .border_1()
        .border_color(rgb(0x4c464a))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(0x493329)).border_color(rgb(ORANGE)))
        .child(strong(name, 13.))
        .on_click(cx.listener(move |ui, _, _, cx| ui.act(a, cx)))
}
impl Launcher {
    fn local_debug(&self) -> bool {
        #[cfg(debug_assertions)]
        if matches!(self.session, Some(Session::Local)) {
            return true;
        }
        false
    }
    fn profile(&self) -> String {
        if self.selected == 0 {
            "Profil resmi".into()
        } else {
            format!("Kustom {}", self.selected)
        }
    }
    fn sidebar(&self, small: bool, cx: &mut Context<Self>) -> Div {
        let mut rail = col()
            .w(px(if small { 184. } else { 220. }))
            .flex_shrink_0()
            .h_full()
            .bg(rgb(PANEL))
            .border_r_1()
            .border_color(rgb(LINE))
            .px_3()
            .py_5()
            .child(
                row()
                    .px_1()
                    .mb_5()
                    .child(
                        artwork("logo.png")
                            .size(px(if small { 34. } else { 42. }))
                            .rounded(px(10.))
                            .object_fit(ObjectFit::Cover),
                    )
                    .child(
                        col()
                            .gap_0()
                            .child(strong("ZokuLauncher", if small { 16. } else { 19. }))
                            .child(label(
                                concat!("v", env!("CARGO_PKG_VERSION"), "  •  Ember"),
                                12.,
                                AMBER,
                            )),
                    ),
            );
        for (page, key, title, _) in PAGES {
            if !self.local_debug() && matches!(page, Page::Servers | Page::News | Page::Mods) {
                continue;
            }
            let active = self.page == page;
            rail = rail.child(
                row()
                    .id(key)
                    .cursor_pointer()
                    .gap_3()
                    .h(px(44.))
                    .px_3()
                    .rounded(px(10.))
                    .border_1()
                    .border_color(if active { rgba(0x51434aff) } else { rgba(0) })
                    .when(active, |d| d.bg(rgb(0x2a2226)))
                    .hover(|d| d.bg(rgb(0x31292e)))
                    .child(icon(key, if active { ORANGE } else { DIM }))
                    .child(
                        label(title, 14., if active { TEXT } else { DIM })
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .on_click(cx.listener(move |ui, _, _, cx| ui.act(Action::Page(page), cx))),
            );
        }
        let (user, kind) = match &self.session {
            None => ("Tamu".to_string(), "Belum masuk"),
            Some(Session::Account(c)) => (
                c.name.clone(),
                if c.support {
                    "Support aktif"
                } else {
                    "ZokuAccount"
                },
            ),
            #[cfg(debug_assertions)]
            Some(Session::Local) => (
                self.game
                    .as_ref()
                    .map(|g| g.name.clone())
                    .unwrap_or("Pemain lokal".into()),
                "Uji lokal",
            ),
        };
        rail.child(div().flex_1())
            .child(
                col()
                    .px_2()
                    .gap_1()
                    .mb_3()
                    .child(label("Server Kazoku", 12., DIM))
                    .child(
                        row()
                            .child(div().size(px(7.)).rounded_full().bg(rgb(
                                if self.status == "Online" {
                                    0x22c55e
                                } else {
                                    AMBER
                                },
                            )))
                            .child(strong(self.status.clone(), 13.)),
                    ),
            )
            .child(
                row()
                    .id("identity")
                    .pt_4()
                    .border_t_1()
                    .border_color(rgb(LINE))
                    .cursor_pointer()
                    .child(
                        artwork("avatar.png")
                            .size(px(38.))
                            .object_fit(ObjectFit::Cover)
                            .rounded_full(),
                    )
                    .child(
                        col()
                            .min_w_0()
                            .gap_0()
                            .child(strong(user, 14.).truncate())
                            .child(label(kind, 12., DIM)),
                    )
                    .on_click(cx.listener(|ui, _, _, cx| ui.act(Action::Page(Page::Settings), cx))),
            )
    }
    fn hero(&self, compact: bool, cx: &mut Context<Self>) -> Div {
        let online = self.status == "Online";
        div()
            .relative()
            .w_full()
            .flex_shrink_0()
            .h(px(if compact { 208. } else { 248. }))
            .rounded(px(16.))
            .overflow_hidden()
            .bg(rgb(CARD))
            .child(
                artwork("ember.png")
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Cover),
            )
            .child(div().absolute().inset_0().bg(linear_gradient(
                180.,
                linear_color_stop(rgba(0x1008110a), 0.),
                linear_color_stop(rgba(0x110d10f7), 1.),
            )))
            .child(div().absolute().inset_0().bg(linear_gradient(
                90.,
                linear_color_stop(rgba(0x1509108c), 0.),
                linear_color_stop(rgba(0x110d1000), 0.85),
            )))
            .child(
                col()
                    .relative()
                    .size_full()
                    .p_5()
                    .justify_between()
                    .border_1()
                    .border_color(rgba(0xffb49250))
                    .rounded(px(16.))
                    .child(
                        row()
                            .justify_between()
                            .child(badge("KAZOKU   /   SURVIVAL", AMBER))
                            .child(badge(
                                self.status.to_uppercase(),
                                if online { 0x22c55e } else { TEXT },
                            )),
                    )
                    .child(
                        col()
                            .gap_1()
                            .child(strong("Zoku Survival SMP", if compact { 31. } else { 38. }))
                            .child(label(
                                "Minecraft Java 1.21.1    •    NeoForge 21.1.268",
                                14.,
                                0xefe4df,
                            ))
                            .child(
                                row()
                                    .mt_2()
                                    .child(button("status", "Cek status", Action::Status, cx))
                                    .child(
                                        row()
                                            .id("details")
                                            .cursor_pointer()
                                            .px_2()
                                            .child(label(
                                                if self.page == Page::Servers {
                                                    "Lihat modpack"
                                                } else {
                                                    "Detail server"
                                                },
                                                13.,
                                                AMBER,
                                            ))
                                            .child(icon("arrow", AMBER))
                                            .on_click(cx.listener(|s, _, _, cx| {
                                                s.act(
                                                    Action::Page(if s.page == Page::Servers {
                                                        Page::Mods
                                                    } else {
                                                        Page::Servers
                                                    }),
                                                    cx,
                                                )
                                            })),
                                    ),
                            ),
                    ),
            )
    }
    fn choices(&self, cx: &mut Context<Self>) -> Div {
        let mut cards = div().flex().gap_3();
        for (id, title, desc, a, active) in [
            (
                "cube",
                "Profil resmi".to_owned(),
                "Mod inti Kazoku",
                Action::Official,
                self.selected == 0,
            ),
            (
                "switch",
                if self.selected == 0 {
                    "Ganti profil".into()
                } else {
                    self.profile()
                },
                "Pilih profil berikutnya",
                Action::Next,
                self.selected != 0,
            ),
            (
                "plus",
                "Buat kustom".into(),
                "Tambahkan mod sendiri",
                Action::Add,
                false,
            ),
        ] {
            cards = cards.child(
                card()
                    .flex_1()
                    .min_w_0()
                    .id((
                        "choice",
                        match a {
                            Action::Official => 0usize,
                            Action::Next => 1,
                            _ => 2,
                        },
                    ))
                    .cursor_pointer()
                    .when(active, |d| d.border_color(rgb(ORANGE)).bg(rgb(0x2c201e)))
                    .hover(|d| d.bg(rgb(0x352931)).border_color(rgb(AMBER)))
                    .child(
                        row()
                            .justify_between()
                            .child(icon(id, AMBER))
                            .when(active, |d| d.child(icon("check", ORANGE))),
                    )
                    .child(
                        col()
                            .gap_1()
                            .child(strong(title, 16.))
                            .child(label(desc, 13., DIM)),
                    )
                    .on_click(cx.listener(move |s, _, _, cx| s.act(a, cx))),
            );
        }
        cards
    }
    fn identity(&self, cx: &mut Context<Self>) -> Div {
        let mut strip = row().flex_wrap().gap_3();
        if self.session.is_none() {
            #[cfg(debug_assertions)]
            {
                strip = strip.child(button("local", "Coba tanpa akun", Action::Local, cx));
            }
            return strip.child(button(
                "login",
                "Masuk dengan ZokuAccount",
                Action::Login,
                cx,
            ));
        }
        if self.editing {
            strip = strip
                .child(
                    row()
                        .id("input")
                        .cursor_pointer()
                        .flex_1()
                        .min_w(px(158.))
                        .h(px(38.))
                        .px_3()
                        .rounded(px(8.))
                        .border_1()
                        .border_color(rgb(ORANGE))
                        .bg(rgb(BG))
                        .child(label(
                            if self.draft.is_empty() {
                                "Nama offline  ▏".into()
                            } else {
                                format!("{}▏", self.draft)
                            },
                            14.,
                            TEXT,
                        ))
                        .on_click(cx.listener(|s, _, w, _| s.focus.focus(w))),
                )
                .child(button("offline", "Gunakan nama", Action::Offline, cx))
                .child(button("ms", "Masuk Microsoft", Action::Microsoft, cx));
        } else {
            strip = strip
                .child(strong(
                    self.game
                        .as_ref()
                        .map(|g| {
                            format!(
                                "{}   •   {}",
                                g.name,
                                if g.access.is_some() {
                                    "Microsoft"
                                } else {
                                    "Offline"
                                }
                            )
                        })
                        .unwrap_or("Pilih identitas game".into()),
                    15.,
                ))
                .child(button(
                    "settings-edit",
                    "Ubah identitas",
                    Action::Settings,
                    cx,
                ));
        }
        strip
    }
    fn content(&self, small: bool, cx: &mut Context<Self>) -> Div {
        let (over, title) = match self.page {
            Page::Home | Page::Servers => (
                "KOMUNITAS KAZOKU",
                PAGES[if self.page == Page::Home { 0 } else { 1 }].3,
            ),
            Page::Mods => ("PUSTAKA GAME", PAGES[2].3),
            Page::News => ("PEMBARUAN KOMUNITAS", PAGES[3].3),
            Page::Settings => ("KONFIGURASI LAUNCHER", PAGES[4].3),
        };
        let mut body = col().p(px(if small { 16. } else { 24. })).gap_4().child(
            row()
                .justify_between()
                .child(
                    col()
                        .gap_0()
                        .child(label(over, 12., AMBER).font_weight(FontWeight::BOLD))
                        .child(strong(title, 28.)),
                )
                .child(
                    row()
                        .id("gear")
                        .cursor_pointer()
                        .rounded_full()
                        .p_3()
                        .bg(rgb(CARD))
                        .hover(|d| d.bg(rgb(LINE)))
                        .child(icon("settings", TEXT))
                        .on_click(
                            cx.listener(|s, _, _, cx| s.act(Action::Page(Page::Settings), cx)),
                        ),
                ),
        );
        let signed = self.session.is_some();
        if self.session.is_none() || self.editing || self.page == Page::Settings {
            body = body.child(self.identity(cx));
        }
        if matches!(self.page, Page::Home | Page::Servers) {
            body = body.child(self.hero(small, cx));
        }
        if self.page == Page::Home && !self.local_debug() {
            let step = if !signed {
                "Masuk dengan ZokuAccount"
            } else if self.game.is_none() {
                "Pilih akun Minecraft atau nama offline"
            } else if !self.instance_ready {
                "Unduh instance"
            } else {
                "Instance siap dimainkan"
            };
            return body.child(card().child(strong(step, 21.)));
        }
        if signed && matches!(self.page, Page::Home | Page::Mods) {
            body = body
                .child(
                    row()
                        .justify_between()
                        .child(strong("Profil permainan", 19.))
                        .child(
                            row()
                                .id("manage")
                                .cursor_pointer()
                                .child(label(
                                    if self.page == Page::Home {
                                        "Kelola modpack"
                                    } else {
                                        "Ganti profil"
                                    },
                                    13.,
                                    AMBER,
                                ))
                                .child(icon("arrow", AMBER))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.act(
                                        if s.page == Page::Home {
                                            Action::Page(Page::Mods)
                                        } else {
                                            Action::Next
                                        },
                                        cx,
                                    )
                                })),
                        ),
                )
                .child(self.choices(cx));
        }
        match self.page {
            Page::Home => self.home(body, cx),
            Page::Servers => self.servers(body),
            Page::Mods if signed => self.mods(body, cx),
            Page::Mods => body.child(
                card()
                    .child(strong("Masuk untuk mengelola profil", 18.))
                    .child(label(
                        "Profil kustom memerlukan Support aktif atau mode uji lokal.",
                        14.,
                        DIM,
                    )),
            ),
            Page::News => self.news_page(body, cx),
            Page::Settings => self.settings(body, cx),
        }
    }
    fn releases(&self) -> Div {
        div()
            .flex()
            .gap_3()
            .child(
                card()
                    .flex_1()
                    .child(label("MODPACK", 11., AMBER))
                    .child(strong("Kazoku Login 0.0.2", 16.))
                    .child(label("NeoForge 21.1.268   •   Minecraft 1.21.1", 13., DIM)),
            )
            .child(
                card()
                    .flex_1()
                    .child(label("LAUNCHER", 11., AMBER))
                    .child(strong(
                        concat!("ZokuLauncher ", env!("CARGO_PKG_VERSION")),
                        16.,
                    ))
                    .child(label("Profil kustom dan perbaikan mod lokal", 13., DIM)),
            )
    }
    fn home(&self, body: Div, cx: &mut Context<Self>) -> Div {
        let link = row()
            .id("see-all")
            .cursor_pointer()
            .child(label("Lihat semua", 13., AMBER))
            .child(icon("arrow", AMBER))
            .on_click(cx.listener(|s, _, _, cx| s.act(Action::Page(Page::News), cx)));
        body.child(
            row()
                .justify_between()
                .child(strong("Versi & catatan rilis", 19.))
                .child(link),
        )
        .child(self.releases())
    }
    fn servers(&self, body: Div) -> Div {
        let mut metrics = div().flex().gap_3();
        for (name, value) in [
            ("SERVER RESMI", "Kazoku"),
            ("MINECRAFT JAVA", "1.21.1"),
            ("NEOFORGE", "21.1.268"),
        ] {
            metrics = metrics.child(
                card()
                    .flex_1()
                    .child(label(name, 11., AMBER))
                    .child(strong(value, 20.)),
            );
        }
        body.child(metrics).child(card().gap_3().child(row().child(icon("server",AMBER)).child(strong("Akses server",18.)))
 .child(label("Gunakan nama yang sudah didaftarkan oleh staf. Identitas game terpisah dari ZokuAccount.",14.,DIM))
 .when_some(self.maintenance.clone(),|d,msg|d.child(label(msg,14.,AMBER))))
    }
    fn mods(&self, body: Div, cx: &mut Context<Self>) -> Div {
        let mut actions = row().flex_wrap().child(button(
            "install",
            "Pasang / Lanjutkan / Perbaiki",
            Action::Install,
            cx,
        ));
        if self.selected != 0 {
            actions = actions
                .child(button("folder", "Mod tambahan", Action::Folder, cx))
                .child(button("archive", "Arsipkan", Action::Archive, cx));
        }
        body.child(card().gap_3().child(row().child(icon("cube",ORANGE)).child(strong(self.profile(),21.)))
 .child(label("Kazoku Login 0.0.2   •   NeoForge 21.1.268   •   Minecraft 1.21.1",14.,DIM))
 .child(label(if self.selected==0{"Mod inti dilindungi. Buat profil kustom untuk menambahkan JAR."}else{"Masukkan JAR tepercaya ke Mod tambahan, lalu pasang ulang. Arsip menyimpan berkas profil."},14.,DIM))
 .child(actions))
    }
    fn news_page(&self, body: Div, cx: &mut Context<Self>) -> Div {
        let feature = div()
            .relative()
            .h(px(180.))
            .rounded(px(16.))
            .overflow_hidden()
            .child(
                artwork("ember.png")
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Cover),
            )
            .child(div().absolute().inset_0().bg(linear_gradient(
                90.,
                linear_color_stop(rgba(0x110d10fa), 0.),
                linear_color_stop(rgba(0x110d1020), 1.),
            )))
            .child(
                col()
                    .relative()
                    .size_full()
                    .p_5()
                    .justify_center()
                    .child(label("KAZOKU   /   CATATAN RILIS", 12., AMBER))
                    .child(strong("Pembaruan komunitas", 27.))
                    .child(
                        row()
                            .mt_2()
                            .child(button("notes", "Muat catatan", Action::Notes, cx)),
                    ),
            );
        let mut view = body.child(feature).child(self.releases());
        if let Some(notes) = &self.news {
            view = view.child(card().child(label(notes.clone(), 14., TEXT)));
        }
        view.child(
            row()
                .flex_wrap()
                .justify_between()
                .child(strong("Pembaruan launcher", 18.))
                .child(button(
                    "upgrade",
                    "Cek dan unduh pembaruan",
                    Action::Upgrade,
                    cx,
                )),
        )
    }
    fn settings(&self, mut body: Div, cx: &mut Context<Self>) -> Div {
        let signed = self.session.is_some();
        let mut ram = row().flex_wrap();
        for gb in [2, 4, 6, 8, 12, 16] {
            ram = ram.child(
                row()
                    .id(("memory", gb as usize))
                    .rounded_full()
                    .px_4()
                    .py_2()
                    .cursor_pointer()
                    .border_1()
                    .bg(rgb(BG))
                    .border_color(rgb(if gb == self.ram { ORANGE } else { LINE }))
                    .hover(|s| s.border_color(rgb(AMBER)))
                    .child(label(
                        format!("{gb} GB"),
                        13.,
                        if gb == self.ram { AMBER } else { TEXT },
                    ))
                    .on_click(cx.listener(move |s, _, _, cx| s.act(Action::Ram(gb), cx))),
            );
        }
        body = body.child(
            card()
                .gap_3()
                .child(strong("Alokasi memori & Java", 19.))
                .child(label(
                    "Batas maksimum RAM game untuk sesi launcher ini",
                    14.,
                    DIM,
                ))
                .child(ram)
                .child(
                    row()
                        .child(label("Java 21 x64", 14., TEXT))
                        .when(signed, |d| {
                            d.child(button("java", "Cek Java", Action::Java, cx))
                        }),
                ),
        );
        if signed {
            let detail = match self.session.as_ref() {
                Some(Session::Account(c)) => format!(
                    "{}   •   ID Support  {}",
                    if c.support {
                        "Support aktif"
                    } else {
                        "Reguler"
                    },
                    c.id
                ),
                _ => "Mode uji lokal   •   Simulasi Support tanpa akun".into(),
            };
            body = body
                .child(
                    card()
                        .gap_3()
                        .child(strong("Direktori game", 19.))
                        .child(label(self.profile(), 14., DIM))
                        .child(
                            row()
                                .flex_wrap()
                                .child(button(
                                    "game-dir",
                                    "Buka folder game",
                                    Action::GameFolder,
                                    cx,
                                ))
                                .child(button(
                                    "verify",
                                    "Verifikasi ulang file",
                                    Action::Install,
                                    cx,
                                )),
                        ),
                )
                .child(
                    row()
                        .justify_between()
                        .child(label(detail, 13., DIM))
                        .child(button("logout", "Keluar", Action::Logout, cx)),
                );
        }
        body
    }
    fn dock(&self, small: bool, cx: &mut Context<Self>) -> Div {
        let (title, action) = if let Some(a) = self.busy {
            if self.message.starts_with("Minecraft berjalan") {
                ("BERMAIN", None)
            } else if matches!(a, Action::Install | Action::Play) {
                ("JEDA", Some(Action::Pause))
            } else {
                ("BATALKAN", Some(Action::Pause))
            }
        } else if self.session.is_none() {
            ("MASUK", Some(Action::Login))
        } else if self.editing {
            ("GUNAKAN NAMA", Some(Action::Offline))
        } else if self.game.is_none() {
            ("PILIH IDENTITAS", Some(Action::Settings))
        } else if !self.instance_ready && !self.local_debug() {
            ("UNDUH INSTANCE", Some(Action::Install))
        } else {
            ("MAIN SEKARANG", Some(Action::Play))
        };
        let mut dock = col()
            .flex_shrink_0()
            .bg(rgb(PANEL))
            .border_t_1()
            .border_color(rgb(LINE))
            .px_5()
            .py_4();
        if !self.message.is_empty() {
            dock = dock.child(label(self.message.clone(), 13., 0xffb889));
        }
        dock.child(
            row()
                .justify_between()
                .gap_3()
                .child(
                    row()
                        .gap_3()
                        .min_w_0()
                        .child(
                            div()
                                .size(px(48.))
                                .rounded(px(10.))
                                .overflow_hidden()
                                .flex_shrink_0()
                                .child(
                                    artwork("ember.png")
                                        .size_full()
                                        .object_fit(ObjectFit::Cover),
                                ),
                        )
                        .child(
                            col()
                                .gap_1()
                                .min_w_0()
                                .child(
                                    strong(
                                        format!("Zoku Survival SMP   ·   {}", self.profile()),
                                        if small { 14. } else { 16. },
                                    )
                                    .truncate(),
                                )
                                .child(
                                    label(
                                        format!(
                                            "NeoForge 21.1.268   •   {} GB RAM   •   Java 21",
                                            self.ram
                                        ),
                                        13.,
                                        DIM,
                                    )
                                    .truncate(),
                                ),
                        ),
                )
                .child(
                    row()
                        .id("play")
                        .h(px(52.))
                        .px(px(if small { 18. } else { 30. }))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(linear_gradient(
                            90.,
                            linear_color_stop(rgb(0xff480a), 0.),
                            linear_color_stop(rgb(ORANGE), 1.),
                        ))
                        .when_some(action, |d, a| {
                            d.cursor_pointer()
                                .hover(|s| s.bg(rgb(AMBER)))
                                .on_click(cx.listener(move |s, _, _, cx| s.act(a, cx)))
                        })
                        .when(action == Some(Action::Play), |d| d.child(icon("play", BG)))
                        .child(label(title, 15., BG).font_weight(FontWeight::EXTRA_BOLD)),
                ),
        )
    }
}
fn append_offline_name(draft: &mut String, text: &str) -> bool {
    if text.is_empty()
        || draft.len() + text.len() > 16
        || !text.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
    {
        return false;
    }
    draft.push_str(text);
    true
}

#[test]
fn offline_name_paste_respects_input_limits() {
    let mut draft = String::from("Zoku");
    assert!(append_offline_name(&mut draft, "QA_123456789"));
    assert_eq!(draft, "ZokuQA_123456789");
    assert!(!append_offline_name(&mut draft, "x"));

    draft.clear();
    assert!(!append_offline_name(&mut draft, "invalid name"));
    assert!(!append_offline_name(&mut draft, "Zokū"));
    assert!(draft.is_empty());
}

impl Render for Launcher {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let small =
            window.viewport_size().width < px(1020.) || window.viewport_size().height < px(680.);
        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, e: &gpui::KeyDownEvent, _, cx| {
                let key = e.keystroke.key.as_str();
                let modifiers = e.keystroke.modifiers;
                if this.editing {
                    match key {
                        "v" if modifiers.secondary() && !modifiers.alt && !modifiers.shift => {
                            if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text())
                            {
                                if append_offline_name(&mut this.draft, text.trim()) {
                                    this.message.clear();
                                } else {
                                    this.message = "Nama offline memakai huruf, angka, atau garis bawah, maksimal 16 karakter.".into();
                                }
                            }
                        }
                        _ if modifiers.control || modifiers.alt || modifiers.platform => {}
                        "enter" => this.act(Action::Offline, cx),
                        "escape" => this.editing = false,
                        "backspace" => {
                            this.draft.pop();
                        }
                        _ => {
                            let s = e.keystroke.key_char.as_deref().unwrap_or(key);
                            if s.len() == 1 && append_offline_name(&mut this.draft, s) {
                                this.message.clear();
                            }
                        }
                    }
                    cx.notify();
                } else if key == "enter" && this.session.is_none() {
                    this.act(Action::Login, cx)
                }
            }))
            .size_full()
            .flex()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .text_size(px(14.))
            .child(self.sidebar(small, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .id(("viewport", self.page as usize))
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .child(self.content(small, cx)),
                    )
                    .child(self.dock(small, cx)),
            )
    }
}
