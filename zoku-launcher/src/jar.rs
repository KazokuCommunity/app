//! Membaca ID mod dari dalam JAR, untuk mengenali mod yang sama walaupun nama berkasnya
//! berbeda atau diambil dari situs yang berbeda.
use anyhow::Result;
use async_zip::base::read::seek::ZipFileReader;
use futures_lite::{future::block_on, io::AsyncReadExt};
use std::{collections::BTreeSet, path::Path};

/// ID dan nama di bagian `[[mods]]` berkas neoforge.mods.toml.
fn parse(text: &str) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line.replace(' ', "").starts_with("[[mods]]");
        } else if inside
            && let Some((key, value)) = line.split_once('=')
            && key.trim() == "modId"
            && let Some(quote) = value.trim().chars().next().filter(|c| "\"'".contains(*c))
            && let Some(id) = value.trim()[1..].split(quote).next()
        {
            ids.insert(id.to_ascii_lowercase());
        }
    }
    ids
}

/// ID mod di dalam satu JAR; kosong bila JAR itu pustaka biasa.
pub fn mod_ids(path: &Path) -> Result<BTreeSet<String>> {
    block_on(async {
        let file = futures_lite::io::BufReader::new(async_fs::File::open(path).await?);
        let mut zip = ZipFileReader::new(file).await?;
        let at = zip.file().entries().iter().position(|entry| {
            entry
                .filename()
                .as_str()
                .is_ok_and(|name| name == "META-INF/neoforge.mods.toml")
        });
        let Some(at) = at else {
            return Ok(BTreeSet::new());
        };
        let mut bytes = Vec::new();
        zip.reader_without_entry(at)
            .await?
            .take(1 << 20)
            .read_to_end(&mut bytes)
            .await?;
        Ok(parse(&String::from_utf8_lossy(&bytes)))
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use async_zip::{Compression, ZipEntryBuilder, base::write::ZipFileWriter};

    /// JAR kecil dengan satu ID mod.
    pub(crate) fn jar(id: &str) -> Vec<u8> {
        let toml = format!("modLoader=\"javafml\"\n[[mods]]\n  modId = \"{id}\" # catatan\n");
        block_on(async {
            let mut zip = ZipFileWriter::new(Vec::new());
            let entry =
                ZipEntryBuilder::new("META-INF/neoforge.mods.toml".into(), Compression::Deflate);
            zip.write_entry_whole(entry, toml.as_bytes()).await.unwrap();
            zip.close().await.unwrap()
        })
    }

    #[test]
    fn id_mod_dibaca_dari_jar() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.jar");
        std::fs::write(&path, jar("Jade")).unwrap();
        assert_eq!(mod_ids(&path).unwrap(), ["jade".to_owned()].into());
        std::fs::write(&path, b"bukan zip").unwrap();
        assert!(mod_ids(&path).is_err());
    }

    #[test]
    fn dependensi_bukan_mod_itu_sendiri() {
        let text = "[[mods]]\nmodId='a'\n[[dependencies.a]]\nmodId=\"minecraft\"\n[[ mods ]]\nmodId=\"b\"\nversion=\"1\"";
        assert_eq!(parse(text), ["a".to_owned(), "b".to_owned()].into());
        assert!(parse("modId=\"x\"").is_empty());
    }
}
