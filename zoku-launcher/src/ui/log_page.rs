use super::*;

/// Warna baris log menurut tingkatnya.
fn tone(line: &str) -> u32 {
    if ["/ERROR]", "/FATAL]", "Exception", "Error:"]
        .iter()
        .any(|mark| line.contains(mark))
    {
        0xff8a80
    } else if line.contains("/WARN]") {
        AMBER
    } else if line.trim_start().starts_with("at ") {
        DIM
    } else {
        TEXT
    }
}

fn mono(line: String, color: u32) -> Div {
    label(line, 11., color).font_family("Consolas")
}

impl Launcher {
    pub(super) fn log_page(&self, cx: &mut Context<Self>) -> Div {
        let mut lines = div()
            .id("log-lines")
            .h(px(360.))
            .overflow_y_scroll()
            .track_scroll(&self.log_scroll)
            .flex()
            .flex_col()
            .p_3()
            .rounded(px(10.))
            .border_1()
            .border_color(rgb(LINE))
            .bg(rgb(0x0e0a0d));
        if self.log.is_empty() {
            lines = lines.child(label(
                "Belum ada log. Log muncul setelah Minecraft dijalankan.",
                13.,
                DIM,
            ));
        }
        for line in &self.log {
            lines = lines.child(mono(line.clone(), tone(line)).flex_shrink_0());
        }
        col()
            .gap_3()
            .child(
                row()
                    .justify_between()
                    .child(label(self.log_name.clone(), 12., DIM))
                    .child(
                        row()
                            .child(button("log-refresh", "Segarkan", Action::RefreshLog, cx))
                            .child(button("log-copy", "Salin", Action::CopyLog, cx))
                            .child(button("log-folder", "Buka folder", Action::OpenLogs, cx)),
                    ),
            )
            .child(lines)
    }

    /// Popup penjelasan saat Minecraft berhenti dengan galat.
    pub(super) fn crash_popup(&self, crash: &crate::crash::Crash, cx: &mut Context<Self>) -> Div {
        let mut body = card()
            .w(px(620.))
            .max_h(px(520.))
            .gap_3()
            .border_color(rgb(ORANGE))
            .child(label("MINECRAFT CRASH", 11., AMBER).font_weight(FontWeight::BOLD))
            .child(strong(crash.cause.clone(), 18.))
            .child(label(crash.advice.clone(), 13., TEXT));
        if !crash.suspects.is_empty() {
            body = body.child(label(
                format!("Mod yang disebut: {}", crash.suspects.join(", ")),
                13.,
                AMBER,
            ));
        }
        if !crash.excerpt.is_empty() {
            let mut excerpt = div()
                .id("crash-excerpt")
                .max_h(px(150.))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .p_3()
                .rounded(px(10.))
                .bg(rgb(0x0e0a0d));
            for line in &crash.excerpt {
                excerpt = excerpt.child(mono(line.clone(), tone(line)).flex_shrink_0());
            }
            body = body.child(excerpt);
        }
        if let Some(name) = crash.report.as_deref().and_then(|path| path.file_name()) {
            body = body.child(label(
                format!("Laporan crash: {}", name.to_string_lossy()),
                11.,
                DIM,
            ));
        }
        let mut actions = row()
            .flex_wrap()
            .justify_end()
            .child(button("crash-copy", "Salin rincian", Action::CopyCrash, cx))
            .child(button(
                "crash-log",
                "Lihat log",
                Action::Page(Page::Log),
                cx,
            ));
        if self.offer_disable {
            actions = actions.child(button(
                "crash-disable",
                "Matikan semua mod tambahan",
                Action::DisableMods,
                cx,
            ));
        }
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x000000b0))
            .occlude()
            .child(body.child(actions.child(button(
                "crash-close",
                "Tutup",
                Action::CloseCrash,
                cx,
            ))))
    }
}
