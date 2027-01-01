//! Halaman Log: hanya baris yang terlihat yang digambar, jadi log panjang tetap ringan.
use super::*;
use gpui::uniform_list;

/// Warna baris log menurut tingkatnya.
pub(super) fn tone(line: &str) -> u32 {
    if ["/ERROR]", "/FATAL]", "Exception", "Error:"]
        .iter()
        .any(|mark| line.contains(mark))
    {
        color(0xff9d8f, 0xa42823)
    } else if line.contains("/WARN]") {
        palette().accent_hover
    } else if line.trim_start().starts_with("at ") {
        color(0x9a8f9a, 0x6e5c68)
    } else {
        color(0xdccfdb, 0x463940)
    }
}

impl Launcher {
    pub(super) fn log_page(&self, cx: &mut Ui) -> Div {
        let name = self
            .log_path
            .as_deref()
            .and_then(|path| path.file_name())
            .map(|name| {
                tr!(
                    "{} · {} lines",
                    "{} · {} baris",
                    name.to_string_lossy(),
                    self.log.len()
                )
            })
            .unwrap_or_default();
        let actions = row()
            .child(label(name, 12., palette().muted).pr_2())
            .child(
                button("log-refresh", t("Refresh", "Segarkan"), Tone::Plain).on_click(cx.listener(
                    |ui, _, _, cx| {
                        ui.load_log();
                        cx.notify()
                    },
                )),
            )
            .child(
                button("log-copy", t("Copy", "Salin"), Tone::Plain).on_click(cx.listener(
                    |ui, _, _, cx| {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(ui.log.join("\n")));
                        ui.message = t("Log copied", "Log disalin").into();
                        cx.notify()
                    },
                )),
            )
            .child(
                button("log-folder", t("Open folder", "Buka folder"), Tone::Plain)
                    .on_click(cx.listener(|ui, _, _, cx| ui.open_folder("game/logs", cx))),
            )
            .child(
                button("log-upload", t("Share log", "Bagikan log"), Tone::Primary)
                    .on_click(cx.listener(|ui, _, w, cx| ui.open(Popup::Upload, w, cx))),
            );
        let lines = self.log.clone();
        let content = if lines.is_empty() {
            empty(
                "log",
                t(
                    "No log yet. It appears after Minecraft has been started.",
                    "Belum ada log. Log muncul setelah Minecraft dijalankan.",
                ),
            )
            .into_any_element()
        } else {
            uniform_list("log-lines", lines.len(), move |range, _, _| {
                range
                    .map(|index| {
                        let line = &lines[index];
                        div()
                            .h(px(18.))
                            .px_3()
                            .whitespace_nowrap()
                            .text_color(rgb(tone(line)))
                            .child(SharedString::from(line.clone()))
                    })
                    .collect::<Vec<_>>()
            })
            .track_scroll(self.log_scroll.clone())
            .with_horizontal_sizing_behavior(gpui::ListHorizontalSizingBehavior::Unconstrained)
            .size_full()
            .into_any_element()
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .pb_5()
            .child(
                self.heading(t("Minecraft log", "Log Minecraft"))
                    .child(actions),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .py_2()
                    .rounded(px(10.))
                    .border_1()
                    .border_color(rgb(palette().border))
                    .bg(rgb(color(0x0f0c13, 0xf3ede7)))
                    .font_family(MONO)
                    .text_size(px(12.))
                    .overflow_hidden()
                    .child(content),
            )
    }
}
