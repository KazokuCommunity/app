//! Tampilan launcher: warna, komponen bersama, dan kerangka jendela.
use crate::{
    Action, Launcher, Load, Menu, Page, Popup, ProfileTab, SAWERIA,
    lang::{t, tr},
    prefs::Variant,
    theme::{Theme, background, color, palette},
    view,
};
use anyhow::Result;
use gpui::{
    Animation, AnimationExt as _, AnyElement, AssetSource, ClickEvent, Context, Div, ElementId,
    FontWeight, Hsla, ObjectFit, ScrollHandle, SharedString, Stateful, StyledImage, Window,
    WindowControlArea, deferred, div, ease_out_quint, img, linear_color_stop, linear_gradient,
    prelude::*, px, relative, rgb, rgba, svg,
};
use std::{borrow::Cow, time::Duration};

mod files;
mod home;
mod library;
mod log;
mod popups;
mod profile;
mod text;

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
            "home" => "M4 11L12 4L20 11V20H15V14H9V20H4Z",
            "cube" => "M12 2L22 7V17L12 22L2 17V7Z M2 7L12 12L22 7 M12 12V22",
            "folder" => "M3 6H9L11 8H21V19H3Z",
            "log" => "M6 2H14L20 8V22H6Z M14 2V8H20 M9 13H17 M9 17H15",
            "gear" => {
                "M4 7H13 M17 7H20 M4 17H7 M11 17H20 M15 5A2 2 0 1 0 15 9A2 2 0 1 0 15 5Z M9 15A2 2 0 1 0 9 19A2 2 0 1 0 9 15Z"
            }
            "lock" => "M5 11H19V21H5Z M8 11V7.5A4 4 0 0 1 16 7.5V11",
            "discord" => {
                "M8 5Q5 5.5 4 6.5Q2 11 2 17Q4 19 7 19.5L8.5 17Q12 18 15.5 17L17 19.5Q20 19 22 17Q22 11 20 6.5Q19 5.5 16 5L15 6.8Q12 6.3 9 6.8Z M8.8 11V13 M15.2 11V13"
            }
            "heart" => {
                "M20.8 4.6A5.5 5.5 0 0 0 13 4.6L12 5.7L11 4.6A5.5 5.5 0 0 0 3.2 12.4L12 21.2L20.8 12.4A5.5 5.5 0 0 0 20.8 4.6Z"
            }
            "search" => "M11 4A7 7 0 1 0 11 18A7 7 0 1 0 11 4Z M16 16L21 21",
            "download" => "M12 3V15 M7 10L12 15L17 10 M4 20H20",
            "refresh" => "M20 11A8 8 0 1 0 18 17 M20 4V11H13",
            "trash" => "M4 7H20 M9 7V4H15V7 M6 7L7 21H17L18 7",
            "upload" => "M12 16V4 M7 9L12 4L17 9 M4 20H20",
            "copy" => "M9 9H20V20H9Z M5 15H4V4H15V5",
            "external" => "M14 4H20V10 M20 4L11 13 M18 14V20H4V6H10",
            "back" => "M15 5L8 12L15 19",
            "next" => "M9 5L16 12L9 19",
            "down" => "M5 9L12 16L19 9",
            "check" => "M4 12L10 18L20 6",
            "warning" => "M12 3L22 20H2Z M12 10V14 M12 17V17.2",
            "sun" => {
                "M12 8A4 4 0 1 0 12 16A4 4 0 1 0 12 8Z M12 2V4 M12 20V22 M2 12H4 M20 12H22 M5 5L6.4 6.4 M17.6 17.6L19 19 M5 19L6.4 17.6 M17.6 6.4L19 5"
            }
            "picture" => "M3 5H21V19H3Z M3 16L9 10L14 15L17 12L21 16",
            "close" => "M6 6L18 18M18 6L6 18",
            "minimize" => "M5 12H19",
            "maximize" => "M6 6H18V18H6Z",
            _ => return Ok(None),
        };
        Ok(Some(Cow::Owned(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path d="{d}" fill="none" stroke="black" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"/></svg>"#).into_bytes())))
    }
}

const DISPLAY: &str = if cfg!(windows) {
    "Bahnschrift"
} else {
    "Roboto Condensed"
};
const MONO: &str = if cfg!(windows) {
    "Consolas"
} else {
    "monospace"
};
const TITLEBAR: f32 = 34.;
const FAST: Duration = Duration::from_millis(140);

type Ui<'a> = Context<'a, Launcher>;

fn row() -> Div {
    div().flex().items_center().gap_2()
}
fn col() -> Div {
    div().flex().flex_col().gap_2()
}
fn label(text: impl Into<SharedString>, size: f32, color: u32) -> Div {
    div()
        .text_size(px(size))
        .text_color(rgb(color))
        .child(text.into())
}
fn strong(text: impl Into<SharedString>, size: f32) -> Div {
    label(text, size, palette().text).font_weight(FontWeight::SEMIBOLD)
}
fn title(text: impl Into<SharedString>, size: f32) -> Div {
    label(text, size, palette().text)
        .font_family(DISPLAY)
        .font_weight(FontWeight::BOLD)
        .line_height(relative(1.15))
}
fn icon(name: &'static str, size: f32, color: u32) -> impl IntoElement {
    svg()
        .path(name)
        .size(px(size))
        .flex_shrink_0()
        .text_color(rgb(color))
}
fn rule() -> Div {
    div()
        .h(px(1.))
        .w_full()
        .flex_shrink_0()
        .bg(rgb(palette().border))
}

#[derive(Clone, Copy, PartialEq)]
enum Tone {
    Primary,
    Plain,
}
fn button(id: impl Into<ElementId>, name: impl Into<SharedString>, tone: Tone) -> Stateful<Div> {
    let (bg, over, line, text) = match tone {
        Tone::Primary => (
            palette().accent,
            palette().accent_hover,
            palette().accent,
            palette().on_accent,
        ),
        Tone::Plain => (
            palette().raised,
            color(0x3a2f40, 0xe4d7cf),
            palette().border,
            palette().text,
        ),
    };
    row()
        .id(id)
        .flex_shrink_0()
        .justify_center()
        .h(px(36.))
        .px(px(14.))
        .rounded(px(8.))
        .border_1()
        .border_color(rgb(line))
        .bg(rgb(bg))
        .cursor_pointer()
        .hover(move |s| s.bg(rgb(over)))
        .active(|s| s.opacity(0.85))
        .child(label(name, 13., text).font_weight(FontWeight::SEMIBOLD))
}
/// Tombol yang sedang tidak bisa dipakai, dengan alasannya sebagai tulisan.
fn unavailable(name: impl Into<SharedString>) -> Div {
    row()
        .flex_shrink_0()
        .justify_center()
        .h(px(36.))
        .px(px(14.))
        .rounded(px(8.))
        .border_1()
        .border_color(rgb(palette().border))
        .child(label(name, 13., palette().muted))
}
fn icon_button(id: impl Into<ElementId>, name: &'static str) -> Stateful<Div> {
    row()
        .id(id)
        .flex_shrink_0()
        .size(px(36.))
        .justify_center()
        .rounded(px(8.))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(palette().raised)))
        .active(|s| s.opacity(0.7))
        .child(icon(name, 18., palette().text))
}
fn chip(text: impl Into<SharedString>, color: u32) -> Div {
    row()
        .flex_shrink_0()
        .h(px(22.))
        .px_2()
        .rounded(px(5.))
        .bg(rgb(palette().raised))
        .child(label(text, 12., color).font_weight(FontWeight::MEDIUM))
}
/// Sakelar nyala atau mati.
fn switch(id: impl Into<ElementId>, on: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex_shrink_0()
        .w(px(40.))
        .h(px(22.))
        .p(px(3.))
        .rounded_full()
        .cursor_pointer()
        .bg(rgb(if on {
            palette().accent
        } else {
            palette().border
        }))
        .flex()
        .when(on, |d| d.justify_end())
        .child(div().size(px(16.)).rounded_full().bg(rgb(if on {
            palette().on_accent
        } else {
            palette().text
        })))
}
fn card() -> Div {
    col()
        .p_4()
        .rounded(px(12.))
        .border_1()
        .border_color(rgb(palette().border))
        .bg(rgb(palette().surface))
}
fn empty(name: &'static str, text: impl Into<SharedString>) -> Div {
    col()
        .py(px(48.))
        .items_center()
        .gap_3()
        .child(icon(name, 30., palette().muted))
        .child(
            label(text, 14., palette().muted)
                .max_w(px(420.))
                .text_center(),
        )
}
/// Penunjuk posisi gulir; ukurannya diambil dari gambar sebelumnya.
fn scrollbar(handle: &ScrollHandle) -> Option<Div> {
    let height = f32::from(handle.bounds().size.height);
    let hidden = f32::from(handle.max_offset().height);
    if hidden < 2. || height < 40. {
        return None;
    }
    let size = (height * height / (height + hidden)).max(28.);
    let at = (-f32::from(handle.offset().y) / hidden).clamp(0., 1.) * (height - size);
    Some(
        div()
            .absolute()
            .right(px(3.))
            .top(px(at))
            .w(px(4.))
            .h(px(size))
            .rounded_full()
            .bg(rgba(color(0xffffff33, 0x3c233033))),
    )
}
/// Daerah yang bisa digulir beserta penunjuk posisinya.
fn scroll(id: impl Into<ElementId>, handle: &ScrollHandle, content: impl IntoElement) -> Div {
    div()
        .relative()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .child(
            div()
                .id(id)
                .size_full()
                .overflow_y_scroll()
                .track_scroll(handle)
                .child(content),
        )
        .children(scrollbar(handle))
}
impl Launcher {
    /// Pilihan berjajar, seperti tab.
    fn segments<T: Copy + PartialEq + 'static>(
        &self,
        id: &'static str,
        items: impl IntoIterator<Item = (T, SharedString)>,
        active: T,
        pick: impl Fn(&mut Self, T, &mut Window, &mut Ui) + Copy + 'static,
        cx: &mut Ui,
    ) -> Div {
        let mut bar = row()
            .gap_1()
            .p(px(3.))
            .flex_shrink_0()
            .rounded(px(9.))
            .bg(rgb(palette().background));
        for (index, (item, name)) in items.into_iter().enumerate() {
            let on = item == active;
            bar = bar.child(
                row()
                    .id((id, index))
                    .h(px(30.))
                    .px_3()
                    .rounded(px(7.))
                    .cursor_pointer()
                    .when(on, |d| d.bg(rgb(palette().raised)))
                    .child(
                        label(name, 13., if on { palette().text } else { palette().muted })
                            .font_weight(FontWeight::MEDIUM),
                    )
                    .on_click(cx.listener(move |ui, _, window, cx| pick(ui, item, window, cx))),
            );
        }
        bar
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
                    .pl_4()
                    .window_control_area(WindowControlArea::Drag)
                    .on_mouse_down(gpui::MouseButton::Left, |_, window, _| {
                        // Windows menggeser jendela lewat window_control_area.
                        if cfg!(not(windows)) {
                            window.start_window_move();
                        }
                    })
                    .child(label(
                        concat!("ZokuLauncher ", env!("CARGO_PKG_VERSION")),
                        12.,
                        palette().muted,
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

    fn sidebar(&self, compact: bool, cx: &mut Ui) -> Div {
        let item = |id: &'static str, name: &'static str, picture, active: bool| {
            row()
                .id(id)
                .relative()
                .h(px(42.))
                .gap_3()
                .px(px(if compact { 0. } else { 14. }))
                .when(compact, |d| d.justify_center())
                .rounded(px(9.))
                .cursor_pointer()
                .when(active, |d| d.bg(rgba(0xff9a3d24)))
                .hover(|d| {
                    d.bg(rgba(if active {
                        0xff9a3d30
                    } else {
                        color(0xffffff12, 0x3c233012)
                    }))
                })
                .child(icon(
                    picture,
                    19.,
                    if active {
                        palette().accent
                    } else {
                        palette().text
                    },
                ))
                .when(!compact, |d| {
                    d.child(label(name, 14., palette().text).font_weight(if active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    }))
                })
        };
        let mut nav = col().gap_1().px_3();
        for (page, id, name, picture) in [
            (Page::Home, "nav-home", t("Home", "Beranda"), "home"),
            (
                Page::Library,
                "nav-library",
                t("Library", "Pustaka"),
                "cube",
            ),
            (
                Page::Files,
                "nav-files",
                t("Installed", "Terpasang"),
                "folder",
            ),
            (Page::Log, "nav-log", t("Logs", "Log"), "log"),
        ] {
            nav = nav.child(
                item(id, name, picture, self.page == page).on_click(cx.listener(
                    move |ui, _, _, cx| {
                        // Menekan Pustaka lagi kembali ke hasil pencarian.
                        ui.library.open = None;
                        ui.go(page, cx)
                    },
                )),
            );
        }
        let links = div()
            .flex()
            .when(compact, |d| d.flex_col().items_center())
            .gap_1()
            .px_3()
            .child(
                icon_button("discord", "discord").on_click(cx.listener(|ui, _, _, cx| {
                    match ui.discord.clone() {
                        Some(link) => ui.open_link(&link, cx),
                        None => {
                            ui.message = t(
                                "The server hasn't provided a Discord link yet.",
                                "Tautan Discord belum tersedia dari server.",
                            )
                            .into();
                            cx.notify()
                        }
                    }
                })),
            )
            .child(
                icon_button("saweria", "heart")
                    .on_click(cx.listener(|ui, _, _, cx| ui.open_link(SAWERIA, cx))),
            )
            .child(
                icon_button("changelog", "log").on_click(cx.listener(|ui, _, _, cx| {
                    ui.open_link(
                        t(
                            "https://zokuy.my.id/changelog/",
                            "https://zokuy.my.id/id/changelog/",
                        ),
                        cx,
                    )
                })),
            )
            .child(
                icon_button("settings", "gear")
                    .on_click(cx.listener(|ui, _, w, cx| ui.open(Popup::Settings, w, cx))),
            );
        let (name, kind) = match &self.game {
            Some(game) if game.microsoft => {
                (game.name.clone(), t("Microsoft account", "Akun Microsoft"))
            }
            Some(game) => (game.name.clone(), t("Offline name", "Nama offline")),
            None => (
                t("Choose account", "Pilih akun").into(),
                t("No name yet", "Belum ada nama"),
            ),
        };
        let account = row()
            .id("account")
            .m_3()
            .p_2()
            .gap_3()
            .when(compact, |d| d.justify_center())
            .rounded(px(10.))
            .cursor_pointer()
            .hover(|d| d.bg(rgba(color(0xffffff12, 0x3c233012))))
            .on_click(cx.listener(|ui, _, w, cx| ui.open(Popup::Account, w, cx)))
            .child(
                artwork("avatar.png")
                    .size(px(36.))
                    .flex_shrink_0()
                    .rounded_full()
                    .object_fit(ObjectFit::Cover),
            )
            .when(!compact, |d| {
                d.child(
                    col()
                        .gap_0()
                        .min_w_0()
                        .child(strong(name, 14.).truncate())
                        .child(label(kind, 12., palette().muted).truncate()),
                )
            });
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .w(px(if compact { 68. } else { 204. }))
            .h_full()
            .bg(rgba(background(0xe6)))
            .border_r_1()
            .border_color(rgba(color(0xffffff14, 0x3c233014)))
            .occlude()
            .child(
                row()
                    .h(px(74.))
                    .gap_3()
                    .when(compact, |d| d.justify_center())
                    .px(px(if compact { 0. } else { 20. }))
                    .child(
                        artwork("logo.png")
                            .size(px(38.))
                            .rounded(px(9.))
                            .object_fit(ObjectFit::Cover),
                    )
                    .when(!compact, |d| d.child(title("Zoku", 24.))),
            )
            .child(nav)
            .child(div().flex_1())
            .child(links)
            .child(account)
    }

    /// Pemilih profil di kiri bilah bawah.
    fn profile_picker(&self, cx: &mut Ui) -> Div {
        let open = self.menu == Some(Menu::Profile);
        let version = self
            .installed_label(self.variant)
            .and_then(|label| label.split(' ').next().map(str::to_owned));
        let detail = match version {
            Some(version) => format!("{version} · {} GB RAM", self.ram()),
            None => t("Not installed", "Belum terpasang").into(),
        };
        let mut picker = row().relative().flex_shrink_0().child(
            row()
                .id("profile")
                .h(px(54.))
                .w(px(216.))
                .px_3()
                .gap_3()
                .rounded(px(10.))
                .border_1()
                .border_color(rgb(if open {
                    palette().accent
                } else {
                    palette().border
                }))
                .bg(rgb(palette().surface))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(palette().raised)))
                .child(icon("cube", 20., palette().accent))
                .child(
                    col()
                        .gap_0()
                        .flex_1()
                        .min_w_0()
                        .child(strong(self.variant.title(), 14.))
                        .child(label(detail, 12., palette().muted).truncate()),
                )
                .child(icon("down", 14., palette().muted))
                .on_click(cx.listener(|ui, _, _, cx| {
                    ui.menu = (ui.menu != Some(Menu::Profile)).then_some(Menu::Profile);
                    cx.notify()
                })),
        );
        if open {
            let mut menu = col().gap_1().p_2();
            for (index, variant) in Variant::ALL.into_iter().enumerate() {
                let active = variant == self.variant;
                let state = match (self.installed_label(variant), self.offer(variant)) {
                    (Some(label), _) => label.split(' ').next().unwrap_or("").to_owned(),
                    (None, Some(None)) => t("Not released", "Belum terbit").into(),
                    (None, Some(Some(offer))) => {
                        tr!(
                            "{} MB download",
                            "Unduh {} MB",
                            offer.size_bytes.div_ceil(1_000_000)
                        )
                    }
                    (None, None) => t("Not installed", "Belum terpasang").into(),
                };
                menu = menu.child(
                    row()
                        .id(("menu-profile", index))
                        .h(px(44.))
                        .px_3()
                        .gap_3()
                        .rounded(px(8.))
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(palette().raised)))
                        .child(
                            div()
                                .w(px(16.))
                                .when(active, |d| d.child(icon("check", 16., palette().accent))),
                        )
                        .child(strong(variant.title(), 14.).flex_1())
                        .child(label(state, 12., palette().muted))
                        .on_click(cx.listener(move |ui, _, _, cx| ui.choose(variant, cx))),
                );
            }
            picker = picker.child(
                deferred(
                    div()
                        .absolute()
                        .left_0()
                        .bottom(px(62.))
                        .w(px(280.))
                        .rounded(px(12.))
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
        picker.child(
            icon_button("profile-settings", "gear")
                .size(px(54.))
                .rounded(px(10.))
                .border_1()
                .border_color(rgb(palette().border))
                .bg(rgb(palette().surface))
                .on_click(
                    cx.listener(|ui, _, w, cx| ui.open(Popup::Profile(ProfileTab::Memory), w, cx)),
                ),
        )
    }

    fn offer(&self, variant: Variant) -> Option<Option<&crate::pack::Offer>> {
        let offers = self.offers.as_ref()?;
        Some(offers.iter().find(|offer| offer.variant == variant))
    }

    fn dock(&self, cx: &mut Ui) -> Div {
        let (mut name, mut action) =
            view::primary(self.busy, self.playing, self.ready, self.game.is_some());
        if self.busy.is_none()
            && self.ready
            && matches!(&self.modpack_check, Load::Done(found) if found.newer.is_some())
        {
            name = t("UPDATE MODPACK", "UPDATE MODPACK");
            action = Some(Action::Install);
        }
        let done = self
            .busy
            .filter(|_| !self.playing)
            .and(view::progress(&self.message));
        let quiet = matches!(action, Some(Action::Pause | Action::Stop));
        let main = div()
            .id("play")
            .relative()
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .w(px(196.))
            .h(px(54.))
            .rounded(px(10.))
            .overflow_hidden()
            .bg(rgb(if quiet {
                palette().raised
            } else {
                palette().accent
            }))
            .when(quiet, |d| d.border_1().border_color(rgb(palette().border)))
            .cursor_pointer()
            .hover(move |d| {
                d.bg(rgb(if quiet {
                    color(0x3a2f40, 0xe4d7cf)
                } else {
                    palette().accent_hover
                }))
            })
            .active(|d| d.opacity(0.88))
            // Tombolnya sendiri terisi selama mengunduh.
            .when_some(done, |d, done| {
                d.child(
                    div()
                        .absolute()
                        .left_0()
                        .top_0()
                        .h_full()
                        .w(relative(done))
                        .bg(rgba(0xff9a3d66)),
                )
            })
            .child(
                title(name, if name.len() > 12 { 17. } else { 24. }).text_color(rgb(if quiet {
                    palette().text
                } else {
                    palette().on_accent
                })),
            )
            .when_some(action, |d, action| {
                d.on_click(cx.listener(move |ui, _, w, cx| ui.act(action, w, cx)))
            });
        let mut info = col().gap_1().flex_1().min_w_0().px_2();
        if !self.message.is_empty() {
            info = info.child(label(self.message.clone(), 13., palette().text).line_clamp(2));
        }
        if self.offer_disable {
            info = info.child(
                row().child(
                    button(
                        "disable-mods",
                        t("Turn off extra mods", "Matikan mod tambahan"),
                        Tone::Plain,
                    )
                    .h(px(28.))
                    .on_click(cx.listener(|ui, _, _, cx| ui.disable_extras(cx))),
                ),
            );
        }
        row()
            .flex_shrink_0()
            .h(px(86.))
            .px_5()
            .gap_4()
            .bg(rgba(background(0xeb)))
            .border_t_1()
            .border_color(rgba(color(0xffffff14, 0x3c233014)))
            .occlude()
            .child(self.profile_picker(cx))
            .child(info)
            .child(main)
    }

    fn disable_extras(&mut self, cx: &mut Ui) {
        self.offer_disable = false;
        self.popups.retain(|p| !matches!(p, Popup::Crash(_)));
        self.change_files(crate::extras::disable_all, cx);
    }

    /// Kepala halaman selain Beranda.
    fn heading(&self, name: &'static str) -> Div {
        row()
            .flex_shrink_0()
            .justify_between()
            .h(px(64.))
            .child(title(name, 28.))
    }
    fn body(&self, cx: &mut Ui) -> AnyElement {
        let shell = |content: Div| {
            col()
                .size_full()
                .px_6()
                .bg(rgba(background(0xf2)))
                .occlude()
                .child(content)
                .into_any_element()
        };
        let content = match self.page {
            Page::Home => self.home(cx),
            Page::Library => shell(self.library_page(cx)),
            Page::Files => shell(self.files_page(cx)),
            Page::Log => shell(self.log_page(cx)),
        };
        if self.page_visit == 0 {
            return content;
        }
        col()
            .size_full()
            .relative()
            .child(content)
            .with_animation(
                ("page", self.page_visit),
                Animation::new(Duration::from_millis(190)).with_easing(ease_out_quint()),
                |page, t| page.opacity(0.48 + 0.52 * t).top(px(8. * (1. - t))),
            )
            .into_any_element()
    }

    /// Penjelasan tunggal untuk keadaan memuat dan gagal.
    fn waiting<T>(
        &self,
        state: &Load<T>,
        retry: impl Fn(&mut Self, &ClickEvent, &mut Window, &mut Ui) + 'static,
        cx: &mut Ui,
    ) -> Option<Div> {
        match state {
            Load::Failed(error) => Some(
                empty("warning", error.clone()).child(
                    button("retry", t("Try again", "Coba lagi"), Tone::Plain)
                        .on_click(cx.listener(retry)),
                ),
            ),
            Load::Idle | Load::Busy => Some(empty("refresh", t("Loading…", "Memuat…"))),
            Load::Done(_) => None,
        }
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
        .hover(move |d| {
            d.bg(if close {
                Hsla::from(rgb(0xc42b1c))
            } else {
                Hsla::from(rgba(color(0xffffff1f, 0x3c23301f)))
            })
        })
        .child(icon(name, 15., palette().text))
        // Windows menangani tombol ini sendiri; platform lain lewat klik.
        .when(cfg!(not(windows)), |d| {
            d.on_click(move |_, window, _| match area {
                WindowControlArea::Min => window.minimize_window(),
                WindowControlArea::Max => window.zoom_window(),
                _ => window.remove_window(),
            })
        })
}

impl Render for Launcher {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let compact = window.viewport_size().width < px(1000.);
        let shade = |angle, from, to| {
            div().absolute().bg(linear_gradient(
                angle,
                linear_color_stop(rgba(from), 0.),
                linear_color_stop(rgba(to), 1.),
            ))
        };
        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|ui, e: &gpui::KeyDownEvent, _, cx| {
                if e.keystroke.key == "escape" {
                    if ui.menu.take().is_some() {
                        cx.notify();
                    } else if !ui.popups.is_empty() {
                        ui.close_popup(cx);
                    } else if ui.page == Page::Library && ui.library.open.take().is_some() {
                        cx.notify();
                    }
                }
            }))
            .size_full()
            .relative()
            .bg(rgb(palette().background))
            .text_color(rgb(palette().text))
            .text_size(px(14.))
            .line_height(relative(1.45))
            // Foto hanya digambar di Beranda; halaman lain menutupinya.
            .when(self.page == Page::Home, |d| {
                d.child(
                    artwork("background.webp")
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .object_fit(ObjectFit::Cover),
                )
                .child(
                    shade(90., background(0xcc), background(0x00))
                        .top_0()
                        .left_0()
                        .h_full()
                        .w(relative(0.7)),
                )
                .child(
                    shade(0., background(0xe6), background(0x00))
                        .bottom_0()
                        .left_0()
                        .w_full()
                        .h(px(320.)),
                )
            })
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .flex()
                    .child(self.sidebar(compact, cx))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .child(
                                self.titlebar().when(self.page != Page::Home, |d| {
                                    d.bg(rgba(background(0xf2)))
                                }),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_h_0()
                                    .overflow_hidden()
                                    .child(self.body(cx)),
                            )
                            .child(self.dock(cx)),
                    ),
            )
            .children(self.popup_layer(window, cx))
            // Bilah judul tetap di atas popup supaya launcher bisa digeser dan ditutup.
            .when(!self.popups.is_empty(), |d| {
                d.child(
                    self.titlebar()
                        .absolute()
                        .top_0()
                        .right_0()
                        .left(px(if compact { 68. } else { 204. })),
                )
            })
    }
}
