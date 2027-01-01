use serde::{Deserialize, Serialize};
use std::cell::Cell;

#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

// Launcher dan field GPUI digambar pada thread UI yang sama.
thread_local! {
    static THEME: Cell<Theme> = const { Cell::new(Theme::Dark) };
}

pub fn set(theme: Theme) {
    THEME.set(theme);
}

pub fn color(dark: u32, light: u32) -> u32 {
    match THEME.get() {
        Theme::Dark => dark,
        Theme::Light => light,
    }
}

pub struct Palette {
    pub background: u32,
    pub surface: u32,
    pub raised: u32,
    pub border: u32,
    pub text: u32,
    pub muted: u32,
    pub accent: u32,
    pub accent_hover: u32,
    pub on_accent: u32,
    pub danger: u32,
    pub success: u32,
}

const DARK: Palette = Palette {
    background: 0x15111a,
    surface: 0x211a26,
    raised: 0x2c2331,
    border: 0x43364a,
    text: 0xf7ecee,
    muted: 0xbfb0be,
    accent: 0xff9a3d,
    accent_hover: 0xffb469,
    on_accent: 0x241303,
    danger: 0xe5533f,
    success: 0x6fcf97,
};

const LIGHT: Palette = Palette {
    background: 0xfaf6ef,
    surface: 0xfffdfa,
    raised: 0xeee6df,
    border: 0xcbbdb7,
    text: 0x271e24,
    muted: 0x665861,
    accent: 0xbd561e,
    accent_hover: 0xa84816,
    on_accent: 0xffffff,
    danger: 0xaf392c,
    success: 0x22734e,
};

pub fn palette() -> &'static Palette {
    match THEME.get() {
        Theme::Dark => &DARK,
        Theme::Light => &LIGHT,
    }
}

pub fn background(alpha: u8) -> u32 {
    (palette().background << 8) | u32::from(alpha)
}
