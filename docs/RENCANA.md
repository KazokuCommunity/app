# Rencana Zoku (keputusan pemilik, 23 Desember 2026)

Dokumen ini mengalahkan `PLAN.md`, `BELUM-TERSEDIA.md`, dan dokumen fase jika isinya berbeda.

## Keputusan

### Akun dan akses
- Anggota dan whitelist tidak dipakai lagi.
- ZokuAccount hanya untuk fitur Support (bagi yang berlangganan).
- Unduh launcher tidak perlu login.
- Memakai launcher tidak perlu ZokuAccount. Cukup login Microsoft, atau isi nama pengguna untuk akun crack (offline).

### ZokuPanel dan ZokuWebsite
- Semua fitur CLI dipindahkan ke ZokuPanel.
- Panel diperbaiki (masih minim fitur dan banyak bug) dan memakai tata letak panel admin pada umumnya.
- Seluruh antarmuka website diperbaiki.
- Palet warna diganti ke tema gelap.
- "Manajemen User" diganti daftar pemain yang ada di server Minecraft. Datanya dari mod `kazoku-login`, yang akan berganti nama menjadi `zokuLoginSystem`.

### zokuLoginSystem
- Fungsinya hanya mengambil info pemain dan mengamankan nama pengguna dari pemakaian di perangkat lain tanpa sepengetahuan pemiliknya.
- Pertama kali masuk server, pemain diminta membuat password. Password disimpan di server Minecraft.
- Password diminta lagi jika pemain pindah perangkat.
- Admin bisa mengganti password pemain dari Panel jika pemain lupa.

### Modpack dan launcher
- Modpack punya tiga versi: **minimal** (hanya mod yang diperlukan), **regular** (lengkap dengan mod opsional), dan **high end** (tampilan paling lengkap, sejak 2026-12-25). Pemain memilih sesuai kemampuan PC.
- Jika RAM PC 8 GB atau kurang, launcher merekomendasikan versi minimal.
- Profil mod kustom dinonaktifkan dulu, disimpan untuk pembaruan berikutnya.

### Lain-lain
- Notifikasi Discord tidak dipakai.
- S3 digantikan penyimpanan disk di server tempat ZokuService dipasang.
- ZokuService, ZokuPanel, dan ZokuWebsite di-host di satu server Alpine dengan domain `zokuy.net` (misalnya `api.zokuy.net` dan `panel.zokuy.net`).

## Urutan kerja

| Tahap | Isi | Status |
|---|---|---|
| 1 | Pangkas: Discord, Anggota + whitelist, S3, profil kustom | Selesai di kode; backend diuji di instalasi lokal Alpine (WSL), belum di server sungguhan |
| 2 | Launcher dan unduhan modpack tanpa login, tombol unduh modpack di website, Support dimatikan | Selesai di kode; backend diuji di instalasi lokal Alpine (WSL), belum di server sungguhan |
| 3 | Pemasangan otomatis Minecraft, NeoForge, dan Java | Selesai di kode; pemasangan asli lulus di Windows, game belum dijalankan, belum dikompilasi untuk Linux |
| 4 | Dua versi modpack dan rekomendasi RAM | Selesai di kode; ganti varian diuji launcher ke layanan lokal |
| 5 | zokuLoginSystem, daftar pemain dan reset password di Panel | Selesai; diuji di server dan game NeoForge nyata pada satu komputer |
| 6 | Fitur CLI ke Panel, tata letak Panel, perbaikan bug, tema gelap website dan panel | Selesai; diuji di browser |
| 7 | Staging di `zokuy.net` dan uji sampai masuk server Minecraft nyata | Sebagian: alur lengkap lulus di WSL Alpine dengan domain buatan. Server asli, sertifikat otomatis, dan email asli belum |
| 8 | Installer, cadangan, monitoring, CI, rilis | Installer server (TUI) dan launcher selesai; rilis belum |

Migrasi database yang sudah ada tidak diedit. Tabel yang tidak dipakai dibiarkan dulu; penghapusannya lewat migrasi baru jika diputuskan.

## Diputuskan setelah tahap 1

- Modpack boleh diunduh publik. Tujuan launcher: pemain bisa main tanpa mengatur launcher pihak lain. Website juga menyediakan unduhan ZIP modpack untuk yang tidak memakai launcher.
- Server Minecraft berada di mesin terpisah dari server Alpine. Jadi mod harus menghubungi ZokuService lewat HTTPS untuk daftar pemain dan reset password; tidak bisa lewat berkas bersama.
- Support dimatikan sementara bersama profil kustom. Saklarnya `SUPPORT` di `zoku-launcher/src/work.rs`, `supportEnabled` di `zoku-panel/Accounts.svelte`, dan penolakan aksi `grant` di API. Tombol **Akun** di website disembunyikan.

## Diputuskan 29 Desember 2026 (launcher 0.2.0)

- Tiap profil modpack punya folder mod sendiri; setelan, config, dan dunia tetap bersama.
- Pustaka memuat mod, shader, dan resource pack dari Modrinth dan CurseForge. Kunci CurseForge hanya ada di server.
- Semua yang memuat tulisan X-ray dilarang di launcher.
- Panel bisa dibuka dengan passkey, di samping kata sandi dan autentikator.
- Ketentuan Layanan dan Kebijakan Privasi tampil di website dan disetujui di launcher. Naskahnya ditulis dari cara kerja kode, belum diperiksa ahli hukum.

## Diputuskan 29 Desember 2026 (bahasa)

- Launcher, website, Panel, dan installer Windows memakai bahasa Inggris sebagai bawaan. Bahasa Indonesia bisa dipilih.
- Pemain lama juga pindah ke bahasa Inggris saat memperbarui launcher.
- zokuManage, `install.sh`, mod login, dan dokumen repo tetap berbahasa Indonesia.

## Mod tambahan dari Modrinth

Diputuskan bersama desain launcher baru: selama Support dimatikan, semua pemain boleh menambah mod dari Modrinth ke profil resmi. Mod modpack tetap terkunci. Profil kustom terpisah tetap nonaktif. Risiko pemain memasang mod curang diterima pemilik.

## Tanda tangan digital dibuang

Diputuskan pemilik setelah tahap 2. Keamanan server (Panel dengan autentikator, API di server Linux) dianggap cukup. Kunci rilis dan kunci updater tidak dipakai lagi; launcher hanya mencocokkan ukuran dan SHA-256 dari data yang dikirim server lewat HTTPS.

Yang diterima dengan keputusan ini: checksum mendeteksi unduhan rusak, tetapi tidak membedakan berkas asli dari berkas yang diganti oleh orang yang menguasai server.

## Belum diputuskan

1. **Folder data game.** Installer launcher bisa memilih folder untuk launcher, tetapi data game (sekitar 2 GB) selalu di folder AppData pemain.

## Diputuskan saat tahap 4 sampai 7

- Admin lain dikelola di halaman **Akun admin**, terpisah dari halaman **Pemain**.
- Kode reservasi nama dihapus. Pemain pertama yang masuk dengan suatu nama membuat password dan menjadi pemiliknya. Lihat [zokuLoginSystem](ZOKU-LOGIN-SYSTEM.md).
- Server dikelola dengan **zokuManage** di terminal. Database tidak dibuka langsung ke jaringan: HeidiSQL masuk lewat penerus yang hanya menerima jaringan rumah, dengan akun terbatas.
- Kalau varian pilihan pemain belum diterbitkan, launcher memasang varian yang ada.

## Catatan teknis

- Tahap 3: launcher memasang game ke folder sendiri (`Kazoku/minecraft`), bukan `.minecraft`. Versi dikunci di `zoku-launcher/src/setup.rs`, termasuk SHA-1 installer NeoForge; mengganti versi NeoForge berarti mengganti keduanya.
- Tahap 3: Java sistem dipakai bila sudah Java 21 x64; kalau tidak, launcher mengambil runtime Java dari Mojang.
- Tahap 1: tabel `members`, `whitelist`, `server_access`, dan `notifications` masih ada di database. Trigger publikasi dari migrasi 004 tetap menulis ke `notifications`; tidak ada yang membacanya.
- Tahap 1: kolom S3 tidak ada lagi. API dan worker wajib punya `ZOKU_STORAGE_DIR`, termasuk di lab lokal.
- Perintah `zoku member`, `zoku whitelist`, dan `zokuservice sync-whitelist` sudah dihapus. Mod tidak lagi memeriksa whitelist.
- Panel tidak bisa membuat admin pertama. Admin pertama dibuat di terminal server lewat `zokuManage admin`; `zokuservice bootstrap` dan `enroll-staff` tetap ada.
- Semua versi modpack harus bisa masuk server yang sama, jadi mod opsional harus mod sisi klien.
- PC "8 GB" sering melaporkan sedikit di bawah atau di atas angka itu; ambang deteksi perlu toleransi.
