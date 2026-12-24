# Rencana: tata letak baru ZokuLauncher (tahap 1 dari 4)

Desain: `docs/superpowers/specs/2026-12-24-launcher-baru-design.md`. Dikerjakan langsung di sesi ini. Tanpa commit sebelum pemilik mengizinkan.

## Batasan

- GPUI 0.2.2, `cargo +1.93.1-x86_64-pc-windows-msvc`; format dengan `cargo +stable fmt`.
- Teks antarmuka Bahasa Indonesia. Tombol utama: `UNDUH`, `MAIN`, `BATAL`.
- Animasi halaman sekitar 200 ms.
- Satu tombol untuk satu tujuan.

## Tugas 1: logika tampilan (tes dulu)

File baru `zoku-launcher/src/view.rs`:

- `fn primary(busy: Option<Action>, playing: bool, signed: bool, ready: bool, has_game: bool) -> (&'static str, Option<Action>)`
  - sibuk dan bermain: `("BERMAIN", None)`; sibuk: `("BATAL", Pause)`
  - belum masuk: `("MASUK", Login)`; belum siap: `("UNDUH", Install)`
  - siap tanpa nama: `("MAIN", Account)`; siap: `("MAIN", Play)`
- `fn progress(message: &str) -> Option<f32>`: membaca `selesai/total` atau `selesai/total MB` di akhir pesan; `None` bila tidak ada atau total 0; maksimum 1.0.

## Tugas 2: jendela dan latar

- `WindowOptions.titlebar` transparan; judul dan tombol kecil/besar/tutup digambar sendiri (`window_control_area`, plus `on_click` di luar Windows).
- `assets/background.webp` disalin dari `kazoku-website/assets/desa-kazoku.webp`, diberi lapisan gelap agar teks terbaca.

## Tugas 3: menu kanan, akun, tombol utama

- Kanan atas: nama + avatar (membuka kotak akun), ikon Pengaturan, garis, ikon Mod. Discord menyusul di tahap 3.
- `Action::Settings` menjadi `Action::Account` (buka/tutup kotak akun).
- Status server diperiksa otomatis saat launcher dibuka, tanpa mengunci tombol utama; klik teks status untuk memeriksa ulang.
- Halaman Server, Berita, dan Beranda lama dihapus. Tombol pembaruan launcher dan catatan rilis pindah ke Pengaturan.
- Halaman Mod sementara: daftar JAR profil resmi bertanda gembok.

## Tugas 4: animasi

- Panel halaman dan kotak akun: geser dari kanan sambil memudar, 200 ms.
- Ikon menu dan tombol utama: sorotan memudar masuk/keluar, 150 ms.
- Tombol X atau Esc menutup panel.

## Tugas 5: periksa

`cargo test` (debug dan release), build release, jalankan, lihat Beranda, Pengaturan, Mod, dan kotak akun.

## Yang perlu diperhatikan

- Jendela minimum 820x540: menu kanan, panel, dan tombol utama tidak boleh bertumpuk.
- Pesan galat panjang tidak boleh menutupi tombol utama.
- Mengetik nama hanya berlaku saat kotak akun terbuka.
- Saat sibuk, kotak akun tidak bisa mengganti identitas.
- Gagal memeriksa status tidak boleh menghapus pesan unduhan.
