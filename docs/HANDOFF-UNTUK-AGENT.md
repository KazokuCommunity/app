# Handoff proyek Kazoku / Zoku

Dokumen ini memberi orientasi awal untuk agent baru. Ia bukan pengganti dokumentasi fase dan kode aktual. Jika dua sumber berbeda, periksa implementasi, migrasi, konfigurasi deploy, dan riwayat Git terbaru; tandai konflik sebelum mengambil keputusan.

## Ringkasan produk

Kazoku adalah ekosistem satu komunitas Minecraft Java dengan tiga aplikasi:

1. **ZokuWebsite** untuk informasi, pendaftaran/akses akun, status, dan unduhan launcher.
2. **ZokuPanel** untuk staf: manajemen ZokuAccount, modpack, operasi, serta rilis launcher/server.
3. **ZokuLauncher** desktop untuk login ZokuAccount, memilih akun Minecraft Microsoft atau nama offline, mengunduh instance/modpack, dan menjalankan Minecraft.

ZokuService adalah backend API, worker, CLI, migrator, dan komponen tanda tangan. Data aplikasi disimpan di PostgreSQL. Modpack/installer dapat disimpan di disk server melalui konfigurasi storage lokal. Instalasi server diarahkan ke satu host Linux dengan Docker Compose/Caddy; server produksi belum boleh dianggap siap hanya karena halaman publik merespons.

## Peta repository

- `kazoku-website/`: TypeScript + Vite.
- `zoku-panel/`: Svelte + Vite.
- `zoku-launcher/`: Rust + GPUI, instalasi profil, JVM, updater, modpack.
- `zoku-service/`: Go API/worker/CLI/migrasi; `integrations/neoforge/` berisi mod Java.
- `contracts/`: kontrak API dan contoh.
- `ops/`: skrip Windows/lab, installer, Compose staging, operasi.
- `docs/`: keputusan, status, panduan per fase.
- `docs/design/launcher-reference/`: referensi visual launcher.

Workspace Bun root hanya mengelola website dan panel. Launcher memakai Cargo; service memakai Go.

## Dokumen yang wajib dipelajari

Baca `README.md`, `docs/PLAN.md`, `docs/BELUM-TERSEDIA.md`, `docs/ALUR-UTAMA.md`, `docs/OPERASI.md`, `docs/SETUP-SERVER-LOKAL.md`, `docs/ZOKUACCOUNT.md`, `docs/WINDOWS.md`, `docs/STATUS-WINDOWS.md`, `docs/F0.md` sampai `docs/F4.md`, kontrak OpenAPI, serta instruksi `AGENTS.md`/skill yang benar-benar ada di checkout. Baca sumber terkait task setelah itu.

Beberapa dokumen masih menyebut Logto, S3 atau TOTP sebagai kondisi lama, sementara keputusan lebih baru mengarah ke ZokuAccount internal, role `admin`/`user`, email OTP untuk login pemain, dan storage lokal server. Jangan salin klaim lama secara otomatis. Verifikasi route, middleware, migrasi, env vars, UI, dan skrip release di versi aktif. Panel publik mungkin masih mensyaratkan MFA staf; jangan menyamakan kebutuhan pemain dengan autentikasi staf tanpa bukti kode.

## Keputusan dan batas

- Akun baru default role `user`; `admin` berwenang mengelola panel. User hanya memakai ZokuAccount/Website/Launcher.
- Pendaftaran menggunakan password minimal 8 karakter. SMTP Gmail dikonfigurasi privat; App Password tidak boleh disimpan atau dicetak ke Git/chat.
- Password dan credential tidak boleh ditaruh dalam dokumen handoff. Jangan baca atau tampilkan `ops/.env.smtp`.
- Modpack diunggah sebagai ZIP, diperiksa worker, lalu diterbitkan dari Panel; arsip berisi `mods/` dan opsional `config/` sesuai `docs/ALUR-UTAMA.md`.
- Launcher perlu Java 21 x64, Minecraft 1.21.1 dan NeoForge 21.1.268 sesuai dokumen saat ini. Bedakan bukti UI, simulasi, build, dan tes game nyata.
- Deployment publik, perubahan Cloudflare/server, kredensial, signing, push/merge/release dan migrasi pada data nyata perlu otorisasi yang sesuai. Jangan menyimpulkan deployment berhasil dari tes lokal.

## Posisi checkout saat handoff

Checkout yang diperiksa: `D:\Project\Zoku\app-git`, branch `main`, upstream `origin/main`. Working tree sudah memiliki perubahan lokal pada `.gitignore` yang menambah `smtp.env.example`; pertahankan dan jangan reset/revert perubahan itu. Jangan menganggap folder saudara `app/` atau `Kazoku-Pindah-Windows/` sebagai checkout aktif tanpa memeriksa.

Cache dependency/build yang diabaikan Git dibersihkan saat handoff: workspace dan package `node_modules`, website/panel `dist`, launcher `target`, serta Gradle `.gradle` dan `build` NeoForge. Semuanya regenerable. `ops/build/`, `out/`, `.env.smtp`, dan data privat tidak disentuh karena dapat berisi toolchain, backup, konfigurasi atau artefak staging yang masih bernilai.

## Status dan risiko yang harus diverifikasi

Dokumentasi proyek mencatat sejumlah gerbang terbuka: uji akun/email nyata, migrasi dan pemulihan terisolasi, game Minecraft nyata lintas OS/GPU, installer/update/rollback bertanda tangan, staging end-to-end, operasi server, backup/WAL, monitoring, serta bukti rilis. Dokumen status dapat tertinggal dari commit terbaru; cocokkan dengan GitHub release, commit, CI dan implementasi sebelum membuat klaim.

Perintah orientasi yang aman:

~~~powershell
git status --short --branch
git log -5 --oneline
Get-Content README.md
Get-Content docs/PLAN.md
Get-Content docs/BELUM-TERSEDIA.md
~~~

Untuk perubahan kode, telusuri owner route/API/UI dan kontraknya, pertahankan perubahan lokal, lalu verifikasi hanya sesuai ruang lingkup dan instruksi pengguna. Jangan membersihkan `ops/build`, `out`, database, storage atau data user tanpa audit isi dan otorisasi eksplisit.

## Prompt untuk agent baru

~~~text
Saya melanjutkan proyek Kazoku/Zoku di checkout yang sedang terbuka. Mulai dengan membaca docs/HANDOFF-UNTUK-AGENT.md dan semua dokumen yang dirujuknya, lalu baca AGENTS.md yang berlaku dan skill relevan. Verifikasi kondisi aktual dengan git status, git log, kode, migrasi, kontrak API, workflow, dan konfigurasi; jangan menganggap klaim dokumentasi lama sebagai kondisi sekarang. Proyek terdiri dari ZokuWebsite (TypeScript/Vite), ZokuPanel (Svelte/Vite), ZokuLauncher (Rust/GPUI), ZokuService (Go API/worker/CLI/PostgreSQL), mod NeoForge, contracts, ops, dan docs.

Hormati keputusan produk: ZokuAccount internal dengan role admin/user; user memakai Website dan Launcher, admin mengelola Panel; password minimum 8 karakter; SMTP rahasia berada di konfigurasi lokal; pemain menggunakan verifikasi email sesuai implementasi terkini; modpack ZIP disimpan/dilayani dari storage server bila konfigurasi lokal aktif. Verifikasi alur auth staf terpisah dari auth pemain. Target launcher yang tercatat: Windows/Linux x64, Java 21, Minecraft 1.21.1, NeoForge 21.1.268.

Sebelum mengedit, laporkan secara ringkas temuan penting, konflik docs-vs-code, perubahan lokal, dan risiko. Jangan reset perubahan yang sudah ada. Jangan membaca, menyalin, atau mengungkap secret. Jangan mengubah server/Cloudflare/akun/kredensial, melakukan push/merge/release, atau menyentuh data produksi tanpa otorisasi yang sesuai. Bedakan build/UI/simulasi dari tes Minecraft nyata. Kerjakan permintaan saya yang sedang aktif, verifikasi hasilnya, dan laporkan file yang berubah serta tes dan batas yang tersisa. Tulis dalam Bahasa Indonesia.
~~~
