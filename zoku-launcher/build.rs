//! Ikon aplikasi Windows. GPUI memakai sumber daya nomor 1 sebagai ikon jendela.
fn main() {
    println!("cargo:rerun-if-changed=assets/zoku.ico");
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon_with_id("assets/zoku.ico", "1")
        .compile()
        .expect("ikon aplikasi gagal ditanam");
}
