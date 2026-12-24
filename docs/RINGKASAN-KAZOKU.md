# Kazoku — Lanjutkan pengembangan di Windows

> **Catatan serah terima 21 Desember 2026.** Untuk kondisi sekarang, mulai dari [handoff](HANDOFF-UNTUK-AGENT.md). Akun sudah tidak memakai Logto, dan checkout aktif adalah clone Git `app-git`.

**Posisi saat pindah dari Linux, 21 Desember 2026.** Prioritas pertama adalah membuka ZokuLauncher di Windows tanpa Logto dan memeriksa profil kustom. Kode untuk F4 serta persiapan F5–F7 sudah ada. Rilis publik masih ditahan. Build berhasil di Linux belum membuktikan aplikasi berjalan di Windows.

## Mulai dari sini

1. Salin ZIP sumber Kazoku-Windows.zip dan checksum ke media lain. Bawa juga cadangan data, arsip Codex, panduan pemulihan dan dokumen ini. Simpan kunci di tempat terpisah. Pertahankan Linux sampai salinan di Windows terbukti dapat digunakan.
2. Ikuti [WINDOWS.md](WINDOWS.md) untuk memeriksa checksum dan mengekstrak sumber ke folder kosong. ZIP berisi folder app. Dokumen ini dibuat setelah ZIP sumber. Salin RINGKASAN-KAZOKU.md ke folder docs di dalam app agar tautan relatif berfungsi.
3. Untuk mencoba launcher, siapkan Windows 11 x64, PowerShell 7.3+, Git, Visual Studio Build Tools dengan Desktop development with C++, MSVC x64 dan Windows SDK, Rustup serta JDK 21 x64. Atur JAVA_HOME. Gradle Wrapper 9.2.1 disertakan.
4. Di PowerShell jalankan perintah berikut. Perintah terakhir membangun mod lalu membuka launcher debug.

~~~powershell
Set-Location C:\dev\app
rustup toolchain install 1.93.1-x86_64-pc-windows-msvc --profile minimal
pwsh -File .\ops\windows.ps1 doctor
pwsh -File .\ops\windows.ps1 launcher-local
~~~

5. Masukkan nama offline, tekan Enter, pilih **Cek Java** lalu **Buat kustom**. Buat dua profil, buka **Mod tambahan**, uji pemasangan dan arsipkan salah satu profil. Pastikan profil lain dan profil resmi tetap utuh. Tutup dan buka ulang. Simulasi disimpan di `%LOCALAPPDATA%\Kazoku\uji-lokal`. Simulasi tidak memberi akses layanan staf.
6. Tombol **Main** perlu instalasi Minecraft Java 1.21.1 dan NeoForge 21.1.268 yang sudah lengkap. Tetapkan ZOKU_MINECRAFT_HOME ke direktori berisi versions, assets dan libraries. Gunakan aset Windows. Login ke server membutuhkan endpoint HTTPS tepercaya. Membuka UI tidak memerlukan game lengkap.
7. Untuk seluruh proyek, tambahkan Bun 1.4.5, Node.js 22.12+ atau 24 LTS, Go 1.27.5. Jalankan `pwsh -File .\ops\windows.ps1 build`. Jalankan `bun run dev` dan `bun run panel` di terminal terpisah. Docker Desktop dengan Linux containers dan WSL 2 dipakai untuk lab backend. Inno Setup 6 untuk distribusi Windows.

## Sumber keputusan dan batas kerja

- [Spesifikasi KazokuCommunity/Devlopment](https://github.com/KazokuCommunity/Devlopment/tree/dbda0890f0d303ec4aa665010bfe178c55561793/Project/planning) bersifat hanya-baca. Lokasi lama di Linux adalah /home/lazy/Devlopments/Project. Pekerjaan implementasi berada di [KazokuCommunity/app](https://github.com/KazokuCommunity/app), sebelumnya /home/lazy/app.
- Gunakan keputusan terbaru pemilik di bawah jika dokumen awal berbeda. Ikuti [PLAN.md](PLAN.md), daftar [BELUM-TERSEDIA.md](BELUM-TERSEDIA.md) dan dokumen per fase. Tanyakan keputusan produk yang masih ambigu. Tulis dokumentasi dalam Bahasa Indonesia.
- Pekerjaan lokal belum di-commit atau di-push. ZIP tidak membawa riwayat Git. Bandingkan hasil ekstraksi dengan clone terpisah sebelum menggabungkan. Jangan menimpa perubahan lokal, commit, push, menerbitkan paket atau membuka produksi tanpa persetujuan pemilik.
- Pemilik adalah penanggung jawab rilis. Penunjukan operator, domain dan anggaran ditunda. Kebijakan retensi data belum dipilih. Ikuti fase yang ada dan catat prasyarat yang belum tersedia.

## Keputusan produk

| Area | Keputusan yang berlaku |
|---|---|
| Sasaran | Satu komunitas dan satu server Minecraft Java Edition dengan NeoForge. Versi mengikuti modpack. Kombinasi saat ini masih kandidat sampai diuji di dunia staging. Bedrock, pilihan loader bebas dan katalog publik di luar cakupan. |
| ZokuAccount | Login untuk membuka launcher dan menentukan Support. Akun dikelola ZokuService dan PostgreSQL dengan role `admin` atau `user`; verifikasi email, kode login, dan pemulihan lewat SMTP. Password minimal 8 karakter. Website dapat menyediakan pendaftaran. Staf memakai sesi dan izin terpisah dengan MFA. |
| Identitas game | Pilih satu identitas aktif di Pengaturan, melalui Microsoft atau nama offline. ZokuAccount berdiri sendiri. Tidak ada penautan ke akun Microsoft, nama offline, login game maupun whitelist. Mode tanpa akun khusus build debug. |
| Server offline | Server harus menerima akun offline. Nama direservasi staf sebelum pendaftaran pertama. Mod meminta kata sandi game khusus saat registrasi dan login berikutnya, termasuk untuk pemain Microsoft pada server offline. Hindari input melalui chat. Simpan salt dan hash Argon2id di berkas server. Tahan pemain dari bergerak, berinteraksi, menggunakan inventaris, chat dan perintah lain sebelum autentikasi. Uji pembatasan, reset, peniruan nama dan keamanan transport sebelum rilis. |
| Support | Admin mengonfirmasi donasi secara manual untuk ZokuAccount. Dua pilihan awal dari pemilik adalah Lifetime US$20 dan bulanan US$2. Pembayaran otomatis ditunda. Tinjau kebijakan monetisasi dan konfirmasi harga sebelum menawarkan ke publik. Bulanan diperpanjang manual. |
| Profil | Support aktif boleh membuat sebanyak mungkin profil kustom, masing-masing memiliki tambahan sendiri. Profil resmi dan mod inti dilindungi. Profil kustom boleh masuk server selama kompatibel. Jika ditolak, sarankan profil resmi. Hak habis atau dicabut tetap menyimpan berkas. Pengarsipan mengeluarkan profil kustom dari daftar. |
| Launcher | Desktop Rust dan GPUI 0.2.2 menggantikan Tauri. Target Windows dan Linux x64. Modrinth menjadi referensi pengalaman pengguna. Changelog aplikasi dan modpack harus dibedakan. Cargo dengan lockfile menjadi jalur build saat ini. Kelayakan Blaze untuk iterasi dan debug belum dibuktikan. |
| Staf dan operasi | ZokuPanel hanya untuk staf. Moderator menangani anggota, release mengelola penerbitan, operator mengelola pemeliharaan, sinkronisasi dan retry Discord, admin juga mengelola Support. System Control terbatas pada status, pemeliharaan dan sinkronisasi. Tidak ada shell jarak jauh. |

## Peta kode dan alur data

- **kazoku-website** memakai TypeScript/Vite. Situs publik menampilkan informasi, status dan unduhan. Lokal di localhost:5173. **zoku-panel** memakai Svelte/Vite di 127.0.0.1:5174. Bun mengelola workspace keduanya.
- **zoku-service** adalah pusat aturan dan data. Klien menggunakan API REST JSON di 127.0.0.1:8080. Lihat [OpenAPI](../contracts/openapi.yaml). Service Go mencakup API, worker, CLI Cobra, migrator Goose dan penandatangan updater. Kueri memakai pgx. PostgreSQL 17 memisahkan database kazoku dan logto. S3 menyimpan objek rilis. Adapter lab satu host menulis whitelist dan menunggu konfirmasi mod.
- **zoku-launcher/src** memuat UI GPUI, akun, profil, pemasangan modpack, eksekusi JVM dan updater. Manifest diverifikasi dengan Ed25519 dan SHA-256. Updater memakai kunci terpisah dan menyimpan installer yang telah diperiksa. Pemasangan masih manual.
- **zoku-service/integrations/neoforge** memuat mod Java Kazoku Login 0.0.2. **contracts** menyimpan skema dan contoh. **ops** berisi skrip Windows, lab, installer dan staging. Produksi direncanakan tetap Linux dengan Caddy, Compose, PostgreSQL, objek S3 dan pemantauan.

## Bukti dan sisa pekerjaan per fase

| Fase | Hasil yang ada | Gerbang berikutnya |
|---|---|---|
| [F0](F0.md) | Prototipe GPUI dan mod login, format akun, uji sintetis Java dan transport lokal. Aplikasi Entra ZokuApp sudah terdaftar. | Periksa jenis akun pribadi dan redirect loopback. Tangkapan layar terakhir hanya organisasi sendiri. Pastikan akses API Minecraft, Xbox dan kepemilikan Java. Tentukan daftar mod, lisensi dan staging. |
| [F1](F1.md) | Lab website, katalog, unggahan, validasi, promosi, penarikan dan pemeriksaan hash. | Ulangi setup bersih dengan Docker, MinIO dan Mailpit. |
| [F2](F2.md) | Alur OIDC simulasi, sesi, MFA, peran, anggota dan audit. | Setelah pemilik siap, uji Logto asli untuk web, launcher, panel dan CLI termasuk email, pemulihan dan logout. |
| [F3](F3.md) | Launcher Linux, perbaikan dan pembaruan profil, uji JVM pengganti, whitelist dan JAR. | Uji GPU, game nyata, login, penolakan akses, restart dan pencabutan pemain aktif. Instalasi otomatis game dasar masih belum ada. |
| [F4](F4.md) | Panel operasi, Support, profil kustom, changelog, notifikasi Discord dan migrasi 004 tersedia. | Migrasi 004 belum diterapkan pada lab asal. Uji dari DB kosong dan salinan 003. Buktikan hak akses, konflik mod, retry, rilis dan rollback. Panel mengalihkan kanal. Operator memulihkan dunia secara terpisah. |
| [F5](OPERASI.md) | Workflow installer dua OS, feed dan verifikasi updater. | Jalankan signing, instalasi bersih, update dan pemulihan. Jalankan T01–T18, beban serta simulasi gangguan. Belum ada paket rilis yang terbukti. |
| F6 | Template Compose dan Caddy staging tersedia. | Siapkan DNS/TLS, identitas, SMTP, penyimpanan, server dan adapter produksi. Uji alur eksternal hingga bermain. Produksi belum diaktifkan. |
| F7 | Metrik, aturan alarm dan skrip restic tersedia. | Pasang pemantauan, jadwalkan cadangan dan latih operator kedua untuk pemulihan penuh. |

Build Linux untuk Go, website, panel dan launcher debug berhasil. Empat program Go berhasil dikompilasi silang menjadi EXE Windows x64. Eksekusi Windows, PowerShell, Gradle, Docker dan GPUI masih perlu diuji di mesin tujuan.

## Memulihkan data dan riwayat

**Data aplikasi.** Bawa seluruh folder ops/build/Kazoku-Backup-Windows, termasuk 01-Konfigurasi.7z, 02-PostgreSQL.7z, 03-Objek.7z, 04-Profil.7z, SHA256SUMS.txt dan PEMULIHAN-WINDOWS.md. Ikuti panduan di folder itu. Kunci berada di ops/build/Kunci-Kazoku-Windows.txt. Pindahkan kunci ke pengelola kata sandi atau media lain. Jangan masukkan arsip, hasil ekstraksi atau kunci ke Git.

Dump berasal dari salinan lab PostgreSQL lokal. Pengujian di salinan terisolasi memulihkan kazoku, logto dan postgres. Jumlah baris cocok di 15 tabel Kazoku dan 80 tabel Logto. Pemeriksaan itu belum mencakup server game, migrasi 004 atau restore Windows. Objek F1 dan F3 disimpan terpisah dalam format S3rver. Profil yang ditemukan hanya uji-lokal. Simpan dunia Minecraft lain secara terpisah bila ada.

**Riwayat Codex.** Arsip 05-Riwayat-Codex-Kazoku.7z berada di folder terpisah ops/build/Kazoku-Codex-Windows. Gunakan kunci yang sama, periksa checksum dan ekstrak dengan 7-Zip ke folder privat di luar proyek. Buka folder Transkrip untuk membaca percakapan. Folder Codex berisi salinan sesi JSONL dan indeks khusus proyek. Jaga kerahasiaannya karena sesi dapat merekam keluaran terminal, lampiran dan informasi lokal. Hindari menimpa folder .codex di Windows. Pemulihan langsung ke daftar chat belum dijamin. Gunakan ringkasan ini untuk membuka percakapan baru meski sesi lama tidak muncul.

## Pesan pembuka untuk Codex di Windows

> Saya melanjutkan proyek Kazoku dari Linux. Baca docs/RINGKASAN-KAZOKU.md, docs/WINDOWS.md, docs/PLAN.md dan docs/BELUM-TERSEDIA.md, lalu periksa kondisi kode lokal. Ikuti keputusan terbaru dan jaga perubahan yang belum masuk Git. Prioritas saya adalah ZokuLauncher debug tanpa Logto di Windows x64. Periksa toolchain, bangun mod dan launcher, bantu uji profil kustom dan catat kendala. Jangan mengubah data lama, mengaktifkan produksi, commit atau push tanpa persetujuan. Gunakan Bahasa Indonesia.
