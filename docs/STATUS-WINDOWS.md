# Kazoku di Windows x64

Salinan kerja berada di `D:\Project\Zoku\app-git`. Buka folder ini di editor. Folder `app` di sebelahnya salinan lama tanpa Git. Alat portabel (Bun, PostgreSQL 17) dan hasil verifikasi di bawah berasal dari folder lama itu; pasang ulang alat di `app-git\ops\build\tools` sesuai [panduan Windows](WINDOWS.md) sebelum memakai perintah yang menunjuk ke sana. Simpan folder transfer di luar repositori. Gunakan [rencana](PLAN.md), [daftar pekerjaan](BELUM-TERSEDIA.md) dan [ringkasan Linux](RINGKASAN-KAZOKU.md) untuk melanjutkan pengembangan.

## Jalankan launcher tanpa akun

Buka Windows PowerShell 5.1 x64 atau PowerShell 7.3+.

~~~powershell
Set-Location D:\Project\Zoku\app-git
.\ops\windows.ps1 doctor
.\ops\windows.ps1 launcher-local
~~~

Masukkan nama offline dan tekan Enter. Pilih **Pengaturan → Cek Java**, **Modpack → Buat kustom**, lalu **Pasang / Lanjutkan / Perbaiki**. Buat profil kedua. Gunakan **Ganti profil** untuk memeriksa pemisahan berkas. **Arsipkan** mempertahankan direktori profil. Lihat [F4](F4.md) untuk alur lengkap. Data uji ada di `%LOCALAPPDATA%\Kazoku\uji-lokal`. Untuk bermain, ikuti prasyarat Minecraft dan NeoForge di [panduan Windows](WINDOWS.md).

## Verifikasi dan pengembangan

~~~powershell
.\ops\windows.ps1 test-local
.\ops\windows.ps1 web
go -C zoku-service test -mod=readonly ./...
.\ops\windows.ps1 service
~~~

`test-local` membangun JAR, menjalankan tes Rust lalu memilih tes instalasi lokal yang membutuhkan Java dan JAR. Tes integrasi F3 yang memerlukan API tetap terpisah. Untuk menjalankan website atau panel dengan Bun lokal, gunakan perintah berikut di terminal masing-masing dari akar proyek.

~~~powershell
& .\ops\build\tools\node_modules\@oven\bun-windows-x64\bin\bun.exe run dev
& .\ops\build\tools\node_modules\@oven\bun-windows-x64\bin\bun.exe run panel
~~~

## Implementasi launcher terbaru

- Antarmuka GPUI mengikuti referensi launcher Nocturne Pyre. Beranda, Server & Realm, Modpack, Berita & Patch, dan Pengaturan sudah dihubungkan.
- Pengaturan menyediakan pilihan RAM 2–16 GB. Pilihan itu diterapkan sebagai batas heap JVM ketika game dijalankan dan kembali ke 4 GB pada sesi baru.
- Logo, avatar, dan ilustrasi Emberfall dibundel ke launcher. Aplikasi tidak memerlukan unduhan gambar saat dibuka.
- Status server dan changelog membaca API publik. Dengan API lokal mati, layar menunjukkan layanan tidak tersedia. Status pemain, ping, dan berita contoh tidak direkayasa.
- UI baru dibangun dan diperiksa langsung pada Windows. Alur nama offline, Java, pergantian halaman, profil dan status diuji. Permainan Minecraft, aksesibilitas formal, skala DPI lain, dan layanan nyata masih belum diverifikasi.

## Kondisi setelah migrasi

- Seluruh 18 entri PERIKSA-SEMUA, dua entri cadangan riwayat Codex dan 103 berkas sumber dalam ZIP cocok saat diverifikasi. Memori proyek serta ringkasan disalin setelah ekstraksi. Arsip privat tetap terenkripsi.
- Skrip mendeteksi Microsoft JDK 21.0.11 x64 dan Bun 1.4.5 lokal. Rust 1.93.1 MSVC dipilih eksplisit untuk Cargo. Java 25 dan Rust stable tetap menjadi default mesin.
- Website dan panel lulus build dengan lockfile tetap. Pemeriksaan Svelte melaporkan nol galat dan nol peringatan.
- Gradle 9.2.1 berhasil menjalankan `jar check`, termasuk AccountsCheck. Pengujian Windows memakai direktori sementara yang sudah ada. Server produksi tetap ditujukan untuk Linux dengan direktori akun privat.
- Build Go 1.27.5 dan tes paket release lulus. Empat program di ops/build/bin adalah migrator.exe, sign-update.exe, zoku.exe dan zokuservice.exe.
- ZokuLauncher debug berhasil dibangun dan jendelanya merespons dalam mode --uji-lokal. Enam tes Rust biasa dan satu tes instalasi lokal lulus. Pengarsipan menolak profil aktif dan mempertahankan berkas saat diarsipkan. Uji instalasi dengan JAR asli memeriksa perbaikan mod inti, pemisahan mod tambahan dan benturan nama.
- Minecraft nyata, login server dan Logto nyata belum diuji. Docker belum terdeteksi. Pemulihan cadangan database, objek dan profil proyek tetap terbuka.
- Pada PostgreSQL 17.12 portabel, migrasi 004 lulus dari database kosong dan versi 003 sintetis. Restore dump 003 sebelum upgrade, penerapan ulang, trigger publikasi dan tes OIDC simulasi juga lulus. Lihat [cara mengulang verifikasi](F1.md#verifikasi-migrasi-di-windows).
- Probe Java F3 lulus setelah classpath Windows diperbaiki. Probe menjalankan kelas Java sintetis dari JAR dan memeriksa argumen serta direktori kerja.

## Batas kerja

Jangan bagikan direktori transfer. Salinan kunci dan konfigurasi privat ditemukan di dalamnya. Simpan kunci terpisah dari arsip dan pertahankan cadangan Linux hingga pemulihan teruji. Ikuti PEMULIHAN-WINDOWS.md di folder transfer sebelum menyiapkan lab. Hindari seed baru pada data lama.

ZIP tidak membawa riwayat Git. Bandingkan dengan clone terpisah sebelum menggabungkan. Rilis publik tetap ditahan.
