use super::*;
mod log_page;
mod mods_page;
use gpui::{
    Animation, AnimationExt as _, AnyElement, AssetSource, Div, FontWeight, ObjectFit,
    SharedString, StyledImage, WindowControlArea, ease_out_quint, img, linear_color_stop,
    linear_gradient, relative, rgb, rgba, svg,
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
            "background.webp" => {
                return Ok(Some(Cow::Borrowed(include_bytes!(
                    "../assets/background.webp"
                ))));
            }
            "avatar.png" => return Ok(Some(Cow::Borrowed(include_bytes!("../assets/avatar.png")))),
            "logo.png" => return Ok(Some(Cow::Borrowed(include_bytes!("../assets/logo.png")))),
            "cube" => "M12 2L22 7V17L12 22L2 17V7Z M2 7L12 12L22 7 M12 12V22 M7 4.5L17 9.5",
            "gear" => {
                "M10.4 2H13.6L14.2 5L16.1 5.8L18.7 4.1L20.9 6.3L19.2 8.9L20 10.8L23 11.4V12.6L20 13.2L19.2 15.1L20.9 17.7L18.7 19.9L16.1 18.2L14.2 19L13.6 22H10.4L9.8 19L7.9 18.2L5.3 19.9L3.1 17.7L4.8 15.1L4 13.2L1 12.6V11.4L4 10.8L4.8 8.9L3.1 6.3L5.3 4.1L7.9 5.8L9.8 5Z M12 8.5A3.5 3.5 0 1 0 12 15.5A3.5 3.5 0 1 0 12 8.5Z"
            }
            "log" => "M6 2H14L20 8V22H6Z M14 2V8H20 M9 13H17 M9 17H15",
            "lock" => "M5 11H19V21H5Z M8 11V7.5A4 4 0 0 1 16 7.5V11",
            "discord" => {
                "M8 5Q5 5.5 4 6.5Q2 11 2 17Q4 19 7 19.5L8.5 17Q12 18 15.5 17L17 19.5Q20 19 22 17Q22 11 20 6.5Q19 5.5 16 5L15 6.8Q12 6.3 9 6.8Z M8.8 11V13 M15.2 11V13"
            }
            "heart" => {
                "M20.8 4.6A5.5 5.5 0 0 0 13 4.6L12 5.7L11 4.6A5.5 5.5 0 0 0 3.2 12.4L12 21.2L20.8 12.4A5.5 5.5 0 0 0 20.8 4.6Z"
            }
            "plus" => "M12 4V20M4 12H20",
            "switch" => "M3 7H20L16 3 M21 17H4L8 21",
            "check" => "M4 12L10 18L20 6",
            "close" => "M6 6L18 18M18 6L6 18",
            "minimize" => "M5 12H19",
            "maximize" => "M6 6H18V18H6Z",
            _ => return Ok(None),
        };
        Ok(Some(Cow::Owned(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path d="{d}" fill="none" stroke="black" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"/></svg>"#).into_bytes())))
    }
}
const BG: u32 = 0x110d10;
const CARD: u32 = 0x1d181c;
const LINE: u32 = 0x393237;
const TEXT: u32 = 0xfef4f8;
const DIM: u32 = 0xbcb2b8;
const ORANGE: u32 = 0xff7a00;
const AMBER: u32 = 0xffa726;
const TITLEBAR: f32 = 32.;
const PAGE_MS: u64 = 200;
const HOVER_MS: u64 = 150;
const VARIANTS: [(prefs::Variant, &str); 3] = [
    (
        prefs::Variant::Minimal,
        "Hanya mod yang diperlukan. Lebih ringan untuk PC dengan RAM kecil.",
    ),
    (
        prefs::Variant::Regular,
        "Lengkap dengan mod opsional untuk tampilan dan kenyamanan.",
    ),
    (
        prefs::Variant::HighEnd,
        "Tampilan paling lengkap. Untuk PC dengan RAM 16 GB dan kartu grafis khusus.",
    ),
];
#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    Home,
    Mods,
    Log,
    Settings,
}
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
    fn identity_label(&self) -> (String, &'static str) {
        match &self.game {
            Some(game) if game.access.is_some() => (game.name.clone(), "Microsoft"),
            Some(game) => (game.name.clone(), "Offline"),
            None => ("Pilih akun".into(), "Belum ada nama"),
        }
    }
    /// Lapisan sorot yang memudar masuk dan keluar mengikuti kursor.
    fn glow(&self, id: &'static str, radius: f32) -> AnyElement {
        let layer = div()
            .absolute()
            .inset_0()
            .rounded(px(radius))
            .bg(rgba(0xff7a0038))
            .border_1()
            .border_color(rgba(0xffa726aa));
        match self.hovered.get(id) {
            Some(&on) => layer
                .with_animation(
                    (id, usize::from(on)),
                    Animation::new(Duration::from_millis(HOVER_MS)),
                    move |layer, t| layer.opacity(if on { t } else { 1. - t }),
                )
                .into_any_element(),
            None => layer.opacity(0.).into_any_element(),
        }
    }
    fn nav_button(
        &self,
        id: &'static str,
        name: &'static str,
        action: Action,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = action == Action::Page(self.page);
        div()
            .id(id)
            .relative()
            .size(px(48.))
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(14.))
            .bg(rgba(if active { 0x3a2620f0 } else { 0x0e0a0d99 }))
            .cursor_pointer()
            .child(self.glow(id, 14.))
            .child(icon(name, if active { ORANGE } else { TEXT }))
            .on_hover(cx.listener(move |ui, on: &bool, _, cx| {
                ui.hovered.insert(id, *on);
                cx.notify();
            }))
            .on_click(cx.listener(move |ui, _, _, cx| ui.act(action, cx)))
    }
    fn titlebar(&self) -> Div {
        row()
            // Tanpa ini lapisan dasar (pemantau fokus) menganggap klik sudah
            // ditangani, sehingga Windows tidak pernah memulai geser jendela.
            .occlude()
            .h(px(TITLEBAR))
            .flex_shrink_0()
            .justify_between()
            .child(
                row()
                    .flex_1()
                    .h_full()
                    .pl_3()
                    .window_control_area(WindowControlArea::Drag)
                    .on_mouse_down(gpui::MouseButton::Left, |_, window, _| {
                        // Windows menggeser jendela lewat window_control_area.
                        if cfg!(not(windows)) {
                            window.start_window_move();
                        }
                    })
                    .child(label(
                        concat!("ZokuLauncher  ", env!("CARGO_PKG_VERSION")),
                        12.,
                        DIM,
                    )),
            )
            .child(
                row()
                    .gap_0()
                    .h_full()
                    .child(window_button("minimize", WindowControlArea::Min))
                    .child(window_button("maximize", WindowControlArea::Max))
                    .child(window_button("close", WindowControlArea::Close)),
            )
    }
    fn brand(&self) -> Div {
        row()
            .absolute()
            .top(px(16.))
            .left(px(28.))
            .gap_3()
            .child(
                artwork("logo.png")
                    .size(px(52.))
                    .rounded(px(12.))
                    .object_fit(ObjectFit::Cover),
            )
            .child(
                col()
                    .gap_0()
                    .child(strong("ZokuLauncher", 20.))
                    .child(label("Kazoku Survival SMP", 12., AMBER)),
            )
    }
    fn account_row(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (name, kind) = self.identity_label();
        row()
            .absolute()
            .top(px(12.))
            .right(px(24.))
            .id("account")
            .occlude()
            .gap_3()
            .cursor_pointer()
            .on_hover(cx.listener(|ui, on: &bool, _, cx| {
                ui.hovered.insert("account", *on);
                cx.notify();
            }))
            .on_click(cx.listener(|ui, _, window, cx| {
                ui.focus.focus(window);
                ui.act(Action::Account, cx)
            }))
            .child(
                col()
                    .gap_0()
                    .items_end()
                    .child(strong(name, 15.))
                    .child(label(kind, 12., DIM)),
            )
            .child(
                div()
                    .relative()
                    .size(px(56.))
                    .child(
                        artwork("avatar.png")
                            .size_full()
                            .rounded_full()
                            .object_fit(ObjectFit::Cover),
                    )
                    .child(self.glow("account", 28.)),
            )
    }
    fn menu(&self, cx: &mut Context<Self>) -> Div {
        col()
            .absolute()
            .top(px(84.))
            .right(px(28.))
            .items_center()
            .gap_3()
            .child(self.nav_button("nav-settings", "gear", Action::Page(Page::Settings), cx))
            .child(div().w(px(28.)).h(px(1.)).bg(rgba(0xffffff55)))
            .child(self.nav_button("nav-mods", "cube", Action::Page(Page::Mods), cx))
            .child(self.nav_button("nav-log", "log", Action::Page(Page::Log), cx))
            .child(self.nav_button("nav-discord", "discord", Action::Discord, cx))
            .child(self.nav_button("nav-saweria", "heart", Action::Saweria, cx))
    }
    fn panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let (over, title) = match self.page {
            Page::Mods => ("PUSTAKA GAME", "Mod"),
            Page::Log => ("CATATAN GAME", "Log Minecraft"),
            _ => ("KONFIGURASI LAUNCHER", "Pengaturan"),
        };
        let content = match self.page {
            Page::Mods => self.mods(cx),
            Page::Log => self.log_page(cx),
            _ => self.settings(cx),
        };
        div()
            .absolute()
            .top(px(84.))
            .bottom(px(8.))
            .flex()
            .flex_col()
            .rounded(px(16.))
            .border_1()
            .border_color(rgb(LINE))
            .bg(rgba(0x140f13f2))
            .occlude()
            .child(
                row()
                    .justify_between()
                    .flex_shrink_0()
                    .px_5()
                    .pt_4()
                    .pb_2()
                    .child(
                        col()
                            .gap_0()
                            .child(label(over, 11., AMBER).font_weight(FontWeight::BOLD))
                            .child(strong(title, 24.)),
                    )
                    .child(
                        row()
                            .id("close-panel")
                            .relative()
                            .size(px(36.))
                            .justify_center()
                            .rounded_full()
                            .cursor_pointer()
                            .hover(|d| d.bg(rgb(LINE)))
                            .child(icon("close", TEXT))
                            .on_click(
                                cx.listener(|ui, _, _, cx| ui.act(Action::Page(Page::Home), cx)),
                            ),
                    ),
            )
            .child(
                div()
                    .id(("panel-scroll", self.page as usize))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px_5()
                    .pb_5()
                    .child(content),
            )
            .with_animation(
                ("panel", self.page as usize),
                Animation::new(Duration::from_millis(PAGE_MS)).with_easing(ease_out_quint()),
                |panel, t| {
                    let shift = 48. * (1. - t);
                    panel
                        .opacity(t)
                        .left(px(24. + shift))
                        .right(px(100. - shift))
                },
            )
            .into_any_element()
    }
    /// Lapisan di belakang jendela yang terbuka; kliknya menutup jendela itu.
    /// Bilah judul tidak ditutupi supaya launcher tetap bisa digeser.
    fn shield(
        &self,
        id: &'static str,
        close: Action,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        div()
            .id(id)
            .absolute()
            .top(px(TITLEBAR))
            .bottom_0()
            .left_0()
            .right_0()
            .occlude()
            .on_click(cx.listener(move |ui, _, _, cx| ui.act(close, cx)))
    }
    /// Popup di tengah layar yang tertutup bila bagian luarnya diklik.
    fn modal(
        &self,
        id: &'static str,
        close: Action,
        body: Div,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.shield(id, close, cx)
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x000000b0))
            .child(body.occlude())
            .with_animation(
                id,
                Animation::new(Duration::from_millis(PAGE_MS)).with_easing(ease_out_quint()),
                |layer, t| layer.opacity(t),
            )
            .into_any_element()
    }
    /// Pilihan modpack sebelum unduhan pertama.
    fn chooser(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut choices = div().flex().gap_3();
        for (index, (variant, about)) in VARIANTS.into_iter().enumerate() {
            let offer = self
                .offers
                .as_ref()
                .map(|list| list.iter().find(|offer| offer.variant == variant));
            let missing = matches!(offer, Some(None));
            let detail = match offer {
                Some(Some(offer)) => format!(
                    "Versi {} · {} MB",
                    offer.version,
                    offer.size_bytes.div_ceil(1_000_000)
                ),
                _ => String::new(),
            };
            // Bila hanya satu yang terbit, itulah yang disorot.
            let only = self.offers.as_ref().is_some_and(|list| list.len() == 1);
            let suggested = !missing && (only || self.recommended == variant);
            choices = choices.child(
                col()
                    .id(("pick", index))
                    .flex_1()
                    .min_w_0()
                    .p_4()
                    .rounded(px(12.))
                    .border_1()
                    .border_color(rgb(if suggested { ORANGE } else { LINE }))
                    .when(suggested, |d| d.bg(rgb(0x2c201e)))
                    .child(
                        row()
                            .justify_between()
                            .child(strong(variant.title(), 18.))
                            .when(suggested && !only, |d| {
                                d.child(label("Disarankan", 12., AMBER))
                            }),
                    )
                    .child(label(about, 13., DIM).flex_1())
                    .child(label(detail, 12., DIM).h(px(18.)))
                    .child(
                        row()
                            .h(px(37.))
                            .justify_center()
                            .rounded(px(9.))
                            .bg(rgb(if suggested { 0xb85800 } else { 0x30292e }))
                            .child(strong(
                                if missing {
                                    "Belum tersedia".into()
                                } else {
                                    format!("Unduh {}", variant.title())
                                },
                                14.,
                            )),
                    )
                    .when(missing, |d| d.opacity(0.45))
                    .when(!missing, |d| {
                        d.cursor_pointer()
                            .hover(|d| d.bg(rgb(0x352931)).border_color(rgb(AMBER)))
                            .on_click(
                                cx.listener(move |ui, _, _, cx| ui.act(Action::Pick(variant), cx)),
                            )
                    }),
            );
        }
        let memory = self
            .memory_gb
            .map(|gb| format!("RAM komputer ini {gb} GB. "))
            .unwrap_or_default();
        let body = card()
            .w(px(760.))
            .p_5()
            .gap_4()
            .child(
                col()
                    .gap_1()
                    .child(strong("Pilih versi modpack", 22.))
                    .child(label(
                        format!("{memory}Semuanya masuk ke server yang sama."),
                        13.,
                        DIM,
                    )),
            )
            .child(choices)
            .child(
                row()
                    .justify_between()
                    .child(label("Bisa diganti nanti di Pengaturan.", 12., DIM))
                    .child(button("chooser-close", "Batal", Action::CloseChooser, cx)),
            );
        self.modal("chooser", Action::CloseChooser, body, cx)
    }
    fn account_box(&self, cx: &mut Context<Self>) -> AnyElement {
        let (name, kind) = self.identity_label();
        let mut content = col().gap_3().child(
            col()
                .gap_0()
                .child(strong(name, 17.))
                .child(label(kind, 12., DIM)),
        );
        if self.session.is_none() {
            #[cfg(debug_assertions)]
            {
                content = content.child(button("local", "Coba tanpa akun", Action::Local, cx));
            }
            content = content.child(button(
                "login",
                "Masuk dengan ZokuAccount",
                Action::Login,
                cx,
            ));
        } else {
            content = content
                .child(
                    row()
                        .id("input")
                        .cursor_pointer()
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
        }
        if !self.message.is_empty() {
            content = content.child(label(self.message.clone(), 12., 0xffb889));
        }
        content
            .absolute()
            .right(px(100.))
            .w(px(300.))
            .p_4()
            .rounded(px(14.))
            .border_1()
            .border_color(rgb(LINE))
            .bg(rgba(0x1a1418fa))
            .occlude()
            .with_animation(
                "account-box",
                Animation::new(Duration::from_millis(PAGE_MS)).with_easing(ease_out_quint()),
                |content, t| content.opacity(t).top(px(TITLEBAR + 64. + 12. * t)),
            )
            .into_any_element()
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
    fn ram_slider(&self, cx: &mut Context<Self>) -> Div {
        const MIN: u8 = 2;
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
            cells = cells.child(
                div()
                    .id(("ram-step", usize::from(gb)))
                    .flex_1()
                    .h_full()
                    .cursor_pointer()
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(move |s, _, _, cx| s.act(Action::Ram(gb), cx)),
                    )
                    .on_mouse_move(cx.listener(move |s, e: &gpui::MouseMoveEvent, _, cx| {
                        if e.pressed_button == Some(gpui::MouseButton::Left) {
                            s.act(Action::Ram(gb), cx)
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
                    .child(bar(center(MIN), center(self.ram_max), LINE))
                    .child(bar(center(MIN), center(self.ram), ORANGE))
                    .child(
                        div()
                            .absolute()
                            .top(px(5.))
                            .left(relative(center(self.ram)))
                            .ml(px(-9.))
                            .size(px(18.))
                            .rounded_full()
                            .bg(rgb(ORANGE))
                            .border_2()
                            .border_color(rgb(TEXT)),
                    )
                    .child(cells),
            )
            .child(
                row()
                    .justify_between()
                    .child(label(format!("{MIN} GB"), 12., DIM))
                    .child(label(format!("{} GB", self.ram_max), 12., DIM)),
            )
    }
    fn memory_card(&self, cx: &mut Context<Self>) -> Div {
        let total = self
            .memory_gb
            .map(|gb| format!("RAM yang bisa dipakai komputer: {gb} GB"))
            .unwrap_or_else(|| "RAM komputer tidak terbaca".into());
        card()
            .gap_3()
            .child(
                row()
                    .justify_between()
                    .child(strong("Memori game", 17.))
                    .child(strong(format!("{} GB", self.ram), 17.).text_color(rgb(AMBER))),
            )
            .child(self.ram_slider(cx))
            .child(label(total, 13., DIM))
            .child(
                row()
                    .flex_wrap()
                    .child(label(
                        "Java 21 x64 dipasang otomatis bila belum ada",
                        13.,
                        TEXT,
                    ))
                    .when(self.session.is_some(), |d| {
                        d.child(button("java", "Cek Java", Action::Java, cx))
                    }),
            )
    }
    fn variant_card(&self, cx: &mut Context<Self>) -> Div {
        let mut choices = div().flex().gap_3();
        for (index, (variant, about)) in VARIANTS.into_iter().enumerate() {
            let active = self.variant == variant;
            choices = choices.child(
                col()
                    .id(("variant", index))
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .p_3()
                    .rounded(px(10.))
                    .border_1()
                    .border_color(rgb(if active { ORANGE } else { LINE }))
                    .when(active, |d| d.bg(rgb(0x2c201e)))
                    .cursor_pointer()
                    .hover(|d| d.border_color(rgb(AMBER)))
                    .child(
                        row()
                            .justify_between()
                            .child(strong(variant.title(), 14.))
                            .when(self.recommended == variant, |d| {
                                d.child(label("Disarankan", 12., AMBER))
                            }),
                    )
                    .child(label(about, 12., DIM))
                    .on_click(cx.listener(move |s, _, _, cx| s.act(Action::Variant(variant), cx))),
            );
        }
        card()
            .gap_3()
            .child(strong("Versi modpack", 17.))
            .child(choices)
            .child(label(
                "Semuanya masuk ke server yang sama. Ganti versi lalu tekan UNDUH.",
                12.,
                DIM,
            ))
    }
    fn java_args_card(&self, cx: &mut Context<Self>) -> Div {
        let text = if self.java_args.is_empty() && !self.typing_args {
            label("Contoh: -XX:+UseZGC -XX:+AlwaysPreTouch", 13., DIM)
        } else {
            let cursor = if self.typing_args { "▏" } else { "" };
            label(format!("{}{cursor}", self.java_args), 13., TEXT)
        };
        let mut card = card()
            .gap_3()
            .child(strong("Argumen Java", 17.))
            .child(label("Ditambahkan setelah argumen bawaan.", 13., DIM))
            .child(
                div()
                    .id("java-args")
                    .cursor_pointer()
                    .w_full()
                    .min_h(px(38.))
                    .px_3()
                    .py_2()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgb(if self.typing_args { ORANGE } else { LINE }))
                    .bg(rgb(BG))
                    .overflow_hidden()
                    .child(text)
                    .on_click(cx.listener(|s, _, window, cx| {
                        s.typing_args = true;
                        s.typing_query = false;
                        s.editing = false;
                        s.focus.focus(window);
                        cx.notify();
                    })),
            );
        if let Err(error) = prefs::parse_java_args(&self.java_args) {
            card = card.child(label(error.to_string(), 13., AMBER));
        }
        card.child(
            row()
                .child(button("paste-args", "Tempel", Action::PasteArgs, cx))
                .child(button("clear-args", "Kosongkan", Action::ClearArgs, cx)),
        )
    }
    fn lookup(&self, state: &Lookup) -> Div {
        match state {
            Lookup::Idle => col(),
            Lookup::Busy => col().child(label("Memeriksa…", 13., DIM)),
            Lookup::Failed(error) => col().child(label(error.clone(), 13., AMBER)),
            Lookup::Done(found) => col()
                .child(label(found.summary.clone(), 14., TEXT))
                .child(label(found.notes.clone(), 12., DIM)),
        }
    }
    fn updates_card(&self, cx: &mut Context<Self>) -> Div {
        let installed = self
            .installed
            .clone()
            .unwrap_or_else(|| "belum terpasang".into());
        let newer_launcher = matches!(&self.launcher_check, Lookup::Done(found) if found.newer);
        let newer_pack = matches!(&self.modpack_check, Lookup::Done(found) if found.newer);
        card()
            .gap_3()
            .child(strong("Pembaruan", 17.))
            .child(
                row()
                    .justify_between()
                    .flex_wrap()
                    .child(label(
                        concat!("ZokuLauncher ", env!("CARGO_PKG_VERSION")),
                        14.,
                        TEXT,
                    ))
                    .child(button(
                        "check-launcher",
                        "Cek pembaruan launcher",
                        Action::CheckLauncher,
                        cx,
                    )),
            )
            .child(self.lookup(&self.launcher_check))
            .when(newer_launcher, |d| {
                d.child(row().child(button("upgrade", "Unduh installer", Action::Upgrade, cx)))
            })
            .child(div().h(px(1.)).w_full().bg(rgb(LINE)))
            .child(
                row()
                    .justify_between()
                    .flex_wrap()
                    .child(label(format!("Modpack {installed}"), 14., TEXT))
                    .child(button(
                        "check-modpack",
                        "Cek pembaruan modpack",
                        Action::CheckModpack,
                        cx,
                    )),
            )
            .child(self.lookup(&self.modpack_check))
            .when(newer_pack, |d| {
                d.child(label(
                    "Dipasang otomatis saat Anda menekan UNDUH atau MAIN.",
                    12.,
                    DIM,
                ))
            })
    }
    fn settings(&self, cx: &mut Context<Self>) -> Div {
        let signed = self.session.is_some();
        let mut body = col()
            .gap_3()
            .child(self.variant_card(cx))
            .child(self.memory_card(cx))
            .child(self.java_args_card(cx));
        if signed {
            body = body.child(
                card()
                    .gap_3()
                    .child(strong("Direktori game", 17.))
                    .child(label(self.profile(), 13., DIM))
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
            );
        }
        body = body.child(self.updates_card(cx));
        if let Some(Session::Account(c)) = &self.session {
            body = body.child(
                row()
                    .justify_between()
                    .child(label(format!("ID Support  {}", c.id), 13., DIM))
                    .child(button("logout", "Keluar", Action::Logout, cx)),
            );
        } else if signed && self.game.is_some() {
            body = body.child(row().justify_end().child(button(
                "logout",
                "Hapus identitas",
                Action::Logout,
                cx,
            )));
        }
        body
    }
    fn dock(&self, cx: &mut Context<Self>) -> Div {
        let (title, action) = view::primary(
            self.busy,
            self.playing,
            self.session.is_some(),
            self.instance_ready || self.local_debug(),
            self.game.is_some(),
        );
        let fraction = self.busy.and(view::progress(&self.message));
        let online = self.status == "Online";
        let mut info = col().gap_1().flex_1().min_w_0();
        if !self.editing && !self.message.is_empty() {
            // Satu baris saja bila tombol di bawahnya ikut tampil.
            let height = if self.offer_disable { 18. } else { 36. };
            info = info.child(div().max_h(px(height)).overflow_hidden().child(label(
                self.message.clone(),
                12.,
                0xffb889,
            )));
        }
        if self.offer_disable {
            info = info.child(
                row().child(
                    row()
                        .id("disable-mods")
                        .occlude()
                        .h(px(26.))
                        .px_3()
                        .rounded(px(8.))
                        .border_1()
                        .border_color(rgb(ORANGE))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(0x493329)))
                        .child(strong("Matikan semua mod tambahan", 12.))
                        .on_click(cx.listener(|ui, _, _, cx| ui.act(Action::DisableMods, cx))),
                ),
            );
        }
        // Selebar isinya saja, supaya sisa bilah bawah tetap menutup panel.
        info = info.child(
            row().child(
                row()
                    .id("server-status")
                    .occlude()
                    .max_w_full()
                    .cursor_pointer()
                    .child(label("SERVER", 12., DIM).font_weight(FontWeight::BOLD))
                    .child(div().size(px(8.)).rounded_full().bg(rgb(if online {
                        0x22c55e
                    } else {
                        AMBER
                    })))
                    .child(strong(self.status.clone(), 13.))
                    .when_some(self.players, |d, (online, max)| {
                        d.child(strong(format!("{online}/{max}"), 13.))
                            .child(label("pemain", 12., DIM))
                    })
                    .when_some(self.maintenance.clone(), |d, msg| {
                        d.child(label(msg, 12., AMBER).min_w_0().truncate())
                    })
                    .on_click(cx.listener(|s, _, _, cx| s.act(Action::Status, cx))),
            ),
        );
        col()
            .flex_shrink_0()
            .gap_0()
            .child(div().h(px(3.)).w_full().when_some(fraction, |track, done| {
                track
                    .bg(rgba(0xffffff22))
                    .child(div().h_full().w(relative(done)).bg(rgb(ORANGE)))
            }))
            .child(
                row()
                    .h(px(84.))
                    .px(px(28.))
                    .gap_4()
                    .child(info)
                    .child(
                        row()
                            .id("play")
                            .occlude()
                            .relative()
                            .h(px(52.))
                            .px_5()
                            .flex_shrink_0()
                            .justify_center()
                            .rounded(px(12.))
                            .child(self.glow("play", 12.))
                            .child(
                                label(title, 30., if action.is_some() { TEXT } else { DIM })
                                    .font_weight(FontWeight::EXTRA_BOLD),
                            )
                            .on_hover(cx.listener(|ui, on: &bool, _, cx| {
                                ui.hovered.insert("play", *on);
                                cx.notify();
                            }))
                            .when_some(action, |d, a| {
                                d.cursor_pointer()
                                    .on_click(cx.listener(move |s, _, _, cx| s.act(a, cx)))
                            }),
                    )
                    .child(div().w(px(1.)).h(px(34.)).bg(rgba(0xffffff55)))
                    .child(
                        col()
                            .gap_0()
                            .flex_shrink_0()
                            .child(strong(format!("Kazoku {}", self.variant.title()), 14.))
                            .child(label(
                                format!(
                                    "{}  •  NeoForge {}",
                                    setup::VERSION,
                                    setup::LOADER.trim_start_matches("neoforge-")
                                ),
                                12.,
                                DIM,
                            )),
                    ),
            )
    }
}
fn window_button(name: &'static str, area: WindowControlArea) -> impl IntoElement {
    let close = area == WindowControlArea::Close;
    div()
        .id(name)
        .w(px(46.))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .occlude()
        .window_control_area(area)
        .hover(move |d| d.bg(rgb(if close { 0xc42b1c } else { LINE })))
        .child(icon(name, TEXT))
        // Windows menangani tombol ini sendiri; platform lain lewat klik.
        .when(cfg!(not(windows)), |d| {
            d.on_click(move |_, window, _| match area {
                WindowControlArea::Min => window.minimize_window(),
                WindowControlArea::Max => window.zoom_window(),
                _ => window.remove_window(),
            })
        })
}
fn append_query(query: &mut String, text: &str) {
    for c in text.chars().filter(|c| !c.is_control()) {
        if query.chars().count() < 60 {
            query.push(c);
        }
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
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shade = |angle, from, to| {
            div().absolute().bg(linear_gradient(
                angle,
                linear_color_stop(rgba(from), 0.),
                linear_color_stop(rgba(to), 1.),
            ))
        };
        let mut stage = div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(self.brand())
            .child(self.account_row(cx))
            .child(self.menu(cx));
        if self.page != Page::Home {
            stage = stage.child(self.panel(cx));
        }
        // Tombol di atas lapisan ini tetap bekerja selagi panel terbuka.
        let behind_panel = (self.page != Page::Home)
            .then(|| self.shield("panel-shield", Action::Page(Page::Home), cx));
        let mut popups = Vec::new();
        if self.editing {
            popups.push(
                self.shield("account-shield", Action::CloseAccount, cx)
                    .into_any_element(),
            );
            popups.push(self.account_box(cx));
        }
        if self.choosing {
            popups.push(self.chooser(cx));
        }
        if let Some(found) = &self.crash {
            popups.push(self.crash_popup(found, cx));
        }
        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, e: &gpui::KeyDownEvent, _, cx| {
                let key = e.keystroke.key.as_str();
                let modifiers = e.keystroke.modifiers;
                if this.crash.is_some() && key == "escape" {
                    this.act(Action::CloseCrash, cx)
                } else if this.choosing && key == "escape" {
                    this.act(Action::CloseChooser, cx)
                } else if this.editing {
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
                } else if this.typing_args {
                    let mut text = this.java_args.clone();
                    match key {
                        "v" if modifiers.secondary() && !modifiers.alt => {
                            return this.act(Action::PasteArgs, cx);
                        }
                        "c" if modifiers.secondary() && !modifiers.alt => {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                            return;
                        }
                        // Ctrl+Backspace menghapus satu argumen.
                        "backspace" if modifiers.secondary() => {
                            let kept = text.trim_end().rfind(' ').map_or(0, |at| at + 1);
                            text.truncate(kept);
                        }
                        _ if modifiers.control || modifiers.platform => return,
                        "enter" | "escape" => {
                            this.typing_args = false;
                            cx.notify();
                            return;
                        }
                        "backspace" => {
                            text.pop();
                        }
                        // Windows tidak mengisi key_char untuk spasi.
                        "space" => text.push(' '),
                        _ => match &e.keystroke.key_char {
                            Some(typed) => text.push_str(typed),
                            None => return,
                        },
                    }
                    this.set_java_args(&text, cx);
                } else if this.typing_query {
                    match key {
                        "v" if modifiers.secondary() && !modifiers.alt => {
                            if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text())
                            {
                                append_query(&mut this.query, &text);
                            }
                        }
                        _ if modifiers.control || modifiers.platform => return,
                        "enter" => return this.act(Action::Search, cx),
                        "escape" => this.typing_query = false,
                        "backspace" => {
                            this.query.pop();
                        }
                        "space" => append_query(&mut this.query, " "),
                        _ => match &e.keystroke.key_char {
                            Some(typed) => append_query(&mut this.query, typed),
                            None => return,
                        },
                    }
                    cx.notify();
                } else if key == "escape" && this.page != Page::Home {
                    this.act(Action::Page(Page::Home), cx)
                } else if key == "enter" && this.session.is_none() {
                    this.act(Action::Login, cx)
                }
            }))
            .size_full()
            .relative()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .text_size(px(14.))
            .child(
                artwork("background.webp")
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .object_fit(ObjectFit::Cover),
            )
            .child(div().absolute().top_0().left_0().size_full().bg(rgba(0x0b080d66)))
            .child(shade(180., 0x0b080dcc, 0x0b080d00).top_0().left_0().w_full().h(px(140.)))
            .child(shade(0., 0x0b080df5, 0x0b080d00).bottom_0().left_0().w_full().h(px(220.)))
            .children(behind_panel)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .flex()
                    .flex_col()
                    .child(self.titlebar())
                    .child(stage)
                    .child(self.dock(cx)),
            )
            .children(popups)
    }
}
