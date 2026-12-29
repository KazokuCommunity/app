//! Bahasa tampilan. Tiap teks ditulis berpasangan di tempatnya dipakai: Inggris lalu Indonesia.
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    En,
    Id,
}

impl Lang {
    pub const ALL: [Self; 2] = [Self::En, Self::Id];
    /// Nama bahasa dalam bahasanya sendiri, supaya tetap terbaca saat salah pilih.
    pub fn name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Id => "Bahasa Indonesia",
        }
    }
}

// Tes memeriksa teks bahasa Indonesia.
static INDONESIAN: AtomicBool = AtomicBool::new(cfg!(test));

pub fn set(lang: Lang) {
    INDONESIAN.store(lang == Lang::Id, Ordering::Relaxed);
}
pub fn indonesian() -> bool {
    INDONESIAN.load(Ordering::Relaxed)
}

pub fn t(en: &'static str, id: &'static str) -> &'static str {
    if indonesian() { id } else { en }
}

/// Seperti `format!`, dengan pola untuk tiap bahasa.
macro_rules! tr {
    ($en:literal, $id:literal $($rest:tt)*) => {
        if $crate::lang::indonesian() {
            format!($id $($rest)*)
        } else {
            format!($en $($rest)*)
        }
    };
}
pub(crate) use tr;
