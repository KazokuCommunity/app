# Rencana implementasi Kazoku

> **Keputusan terbaru ada di [RENCANA.md](RENCANA.md).**

> **Catatan sejarah.** Dokumen ini ditulis saat akun masih memakai Logto. Sekarang akun dikelola ZokuService dengan PostgreSQL; ikuti [panduan ZokuAccount](ZOKUACCOUNT.md) untuk konfigurasi dan login. Bagian di bawah yang menyebut Logto, OIDC, atau bucket S3 wajib tidak berlaku lagi untuk instalasi baru. Berkas rilis bisa disimpan di disk server ([setup server](SETUP-SERVER-LOKAL.md)).

**Status terbaru** — Implementasi [F4](F4.md) dan perangkat [distribusi, staging dan operasi F5–F7](OPERASI.md) tersedia di repo. Penerimaan dan rilis publik masih tertunda. Lihat [daftar pekerjaan tersisa per tahap](BELUM-TERSEDIA.md).

**F3 sudah diuji di lab Linux.** [Hasil F3 dan syarat uji pemain pertama](F3.md). [Verifikasi Logto asli masih terbuka](F2.md). Lihat [hasil F0 dan prasyarat yang masih terbuka](F0.md) serta [panduan dan hasil uji F1](F1.md). Keputusan terbaru pemilik proyek: ZokuAccount khusus akses ZokuLauncher, identitas Minecraft berdiri sendiri, akun game offline memakai kata sandi terpisah tanpa tautan ZokuAccount, Support boleh membuat banyak profil kustom, launcher menampilkan changelog, dan desktop memakai GPUI. Sumber spesifikasi: `KazokuCommunity/Devlopment` pada commit `dbda0890f0d303ec4aa665010bfe178c55561793`. Repo `app` masih kosong pada pemeriksaan awal sebelum implementasi. Semua jalur di bawah relatif terhadap akar repo `app`.

## Tujuan dan batas

Bangun alur dari website Kazoku, pembuatan ZokuAccount untuk masuk ke ZokuLauncher, pemilihan akun Microsoft atau nama offline di pengaturan launcher, pemasangan modpack NeoForge, sampai bermain di satu server Minecraft Java; staf mengelola anggota, whitelist, rilis, dan layanan melalui ZokuPanel atau CLI ZokuService. MVP internal mencakup F0–F3, sedangkan publikasi melalui F4–F6 dan operasi rutin F7. Sumber: [brief](https://github.com/KazokuCommunity/Devlopment/blob/dbda0890f0d303ec4aa665010bfe178c55561793/Project/docs/PRODUCT-BRIEF.md), [rencana utama](https://github.com/KazokuCommunity/Devlopment/blob/dbda0890f0d303ec4aa665010bfe178c55561793/Project/planning/MAIN.md), [tahapan](https://github.com/KazokuCommunity/Devlopment/blob/dbda0890f0d303ec4aa665010bfe178c55561793/Project/planning/02-TAHAP-KERJA.md).

Di luar cakupan: Bedrock, katalog modpack publik atau loader bebas, akun Modrinth, jaminan kompatibilitas mod tambahan, pembayaran otomatis, dan kontrol shell/host jarak jauh dari API. Paket Support dicatat dan diberikan manual setelah konfirmasi admin; monetisasi publik menunggu tinjauan ketentuan yang berlaku. Versi Minecraft, build NeoForge, dan daftar mod menunggu pembuktian di dunia uji. Sumber: `Project/docs/PRODUCT-BRIEF.md`, `Project/planning/04A-REFERENSI-MODRINTH.md`, `Project/planning/05-ZOKUSERVICE.md`, `Project/planning/08-SERVER-MODPACK.md`.

## Fitur dan sumber

| Fitur | Sumber di `Devlopment` | Tahap |
|---|---|---|
| Landing, panduan, status server, daftar installer dan unduhan | `Project/docs/REQUIREMENTS.md`; `Project/planning/03-WEBSITE-PANEL.md`; `Project/draf/kazoku-website/`; `Project/docs/assets/kazoku-website-mockup.png` | F1–F3 |
| ZokuAccount melalui Logto untuk akses launcher; identitas game Microsoft/offline terpisah; sesi staf dan MFA | `Project/docs/DECISIONS.md` D-005/D-013; `Project/planning/07-DATA-AKSES.md` | F1–F2 |
| Panel staf untuk member, whitelist, rilis, Support, audit dan integrasi | `Project/docs/REQUIREMENTS.md`; `Project/planning/03-WEBSITE-PANEL.md` | F2–F4 |
| Launcher: identitas game di pengaturan, profil original tetap, instalasi/perbaikan/pembaruan, log, updater | `Project/planning/04-ZOKULAUNCHER.md`; `Project/planning/04A-REFERENSI-MODRINTH.md`; `Project/planning/prototipe-launcher/`; `Project/docs/assets/zoku-launcher-mockup.png` | F0, F3–F5 |
| Banyak profil kustom per akun Support tanpa batas jumlah tetap; mod tambahan, mod inti terkunci, profil original tidak dapat dihapus, fallback resmi | `Project/docs/DECISIONS.md` D-009/D-010; `Project/planning/04-ZOKULAUNCHER.md`; `Project/planning/07-DATA-AKSES.md` | F4 |
| Changelog aplikasi launcher dan modpack yang ditampilkan menurut rilis | `Project/planning/05-ZOKUSERVICE.md`; `Project/planning/06-KONTRAK-API.md`; keputusan terbaru pemilik proyek | F3–F4 |
| ZokuService API, pekerja, CLI Windows/Linux dan pengelolaan rilis | `Project/planning/05-ZOKUSERVICE.md`; `Project/planning/06-KONTRAK-API.md` | F1–F4 |
| Manifest modpack bertanda tangan, distribusi berkas, adapter server dan whitelist | `Project/planning/08-SERVER-MODPACK.md`; `Project/planning/09-ALUR-INTEGRASI.md` | F0, F3–F4 |
| Notifikasi Discord, deployment, pemantauan, cadangan, pemulihan | `Project/planning/05-ZOKUSERVICE.md`; `Project/planning/11-DEPLOYMENT.md`; `Project/planning/12-OPERASI.md` | F4–F7 |

## Arsitektur dan stack

Satu monorepo, dengan ZokuService sebagai pemilik data bisnis dan API tunggal bagi website, panel, launcher, CLI, serta adapter game. Pilihan teknis `Project/planning` dipakai kecuali pilihan desktop yang diganti oleh pemilik proyek. Website mempertahankan HTML/CSS/aset draf dan menambah TypeScript/Vite; panel memakai Svelte 5/TypeScript; Bun Workspaces mengunci dependensi **website dan panel saja**. ZokuLauncher dibuat sepenuhnya dalam Rust dengan GPUI untuk antarmuka native, serta modul Rust untuk akun, berkas, profil, proses game dan pembaruan. Cargo dengan `Cargo.lock` menjadi jalur build utama; Blaze boleh diuji untuk iterasi lokal jika kompatibel, tanpa menjadi syarat rilis. GPUI dipilih sesuai keputusan pemilik untuk satu bahasa pada UI dan logika desktop; versi dependensinya dikunci karena API GPUI masih aktif berkembang. GPUI tidak menyediakan alur pengemasan/updater Tauri, sehingga installer Windows/Linux, tanda tangan, feed pembaruan dan pemulihan installer dirancang serta diuji sebagai bagian terpisah. Backend Go modular memakai `net/http`, Cobra, pgx/sqlc/Goose, PostgreSQL 17 untuk data bisnis, dan Logto OSS dengan database identitas terpisah. REST JSON/OpenAPI 3.1 menjadi kontrak. Penyimpanan objek S3 mengirim artefak dengan URL sementara; SHA-256 dan tanda tangan Ed25519 melindungi manifest. Adapter NeoForge Java menyinkronkan server dan mod autentikasi server mengelola login offline. Produksi awal memakai Linux, Caddy, Compose untuk layanan aplikasi, systemd untuk game, PostgreSQL terkelola, GitHub Actions/GHCR, dan metrik Prometheus/Grafana/Alertmanager. Alasan: satu pusat aturan dan transaksi untuk skala satu komunitas/server; proses API dan pekerja dapat dioperasikan terpisah; desktop native memegang akses berkas/game; situs statis tetap menampilkan panduan saat API terganggu. Sumber dasar: `Project/planning/01-ARSITEKTUR.md`, `Project/planning/11-DEPLOYMENT.md`; keputusan GPUI terbaru pemilik proyek. [Dokumentasi pemasangan GPUI](https://gpui.rs/docs/installation/), [Windows](https://gpui.rs/docs/platforms/windows/), [Linux](https://gpui.rs/docs/platforms/linux/).

**Batas identitas:** ZokuAccount dipakai untuk masuk ke ZokuLauncher dan menentukan hak Support pada launcher. Pemain mengatur identitas Minecraft secara terpisah: sign-in akun Microsoft resmi atau memasukkan nama offline. Tidak ada tautan ZokuAccount ke akun Microsoft, nama offline, whitelist, atau akun login game. Website dapat menyediakan pendaftaran ZokuAccount; sesi staf untuk panel/CLI tetap memakai Logto dengan peran terpisah. Kata sandi ZokuAccount tidak dikirim ke server Minecraft.

**Keputusan akses server:** server menerima pemain offline. Mod server meminta pemain baru mendaftarkan **kata sandi game yang terpisah** dan meminta login pada koneksi berikutnya. Sebelum login berhasil, pemain tidak dapat bergerak, berinteraksi, memakai inventaris, chat, atau perintah selain autentikasi. Mod menyimpan identitas game, salt unik, dan hash kata sandi adaptif (rancangan Argon2id) di berkas data server Minecraft, bukan kata sandi asli. Berkas ditulis atomik, dibatasi izin aksesnya, dan dicadangkan terenkripsi. Nama/UUID yang diajukan klien offline tidak membuktikan kepemilikan; staf harus memiliki prosedur reservasi nama sebelum pendaftaran pertama agar orang lain tidak dapat lebih dulu mengklaim nama itu. Sesi login, batas percobaan, reset oleh staf dengan audit, dan pengujian transport kredensial menjadi syarat rilis. Jika masukan kata sandi melalui chat/perintah dapat terekam atau terlihat, gunakan UI mod klien dari modpack dan jalur terlindungi; jangan kirim kata sandi melalui chat. `Project/planning/MAIN.md`, `07-DATA-AKSES.md`, dan `08-SERVER-MODPACK.md` mengusulkan tautan ZokuAccount serta `online-mode=true`; keputusan terbaru pemilik proyek menggantikan bagian tersebut untuk akun offline. [OWASP merekomendasikan hash adaptif dan salt untuk penyimpanan kata sandi](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html).

## Susunan folder yang direncanakan

```text
docs/PLAN.md
.github/workflows/
package.json  bun.lock  .bun-version  # hanya website/panel
kazoku-website/          # HTML/CSS draf, aset, TypeScript/Vite
zoku-panel/              # Svelte staf
zoku-launcher/Cargo.toml  # paket desktop Rust/GPUI
zoku-launcher/Cargo.lock
zoku-launcher/src/       # UI GPUI, akun, Minecraft, unduhan, profil, updater
zoku-service/cmd/        # API, worker, CLI, migrator
zoku-service/internal/   # domain, HTTP, auth, store, jobs, integrasi
zoku-service/db/         # migrasi, query, sqlc
zoku-service/integrations/neoforge/ # adapter dan mod login server; UI klien bila diperlukan
contracts/               # OpenAPI, skema manifest, contoh payload
packages/                # tipe/komponen yang benar-benar dibagi
ops/                     # Compose, Caddy, systemd, runbook
```

Susunan mengadaptasi `Project/planning/01-ARSITEKTUR.md` dari root `Project/` di repo sumber ke root repo `app`; jangan menyalin draf sebagai aplikasi final sebelum tahap terkait.

## Model data dan kontrak API

Database aplikasi `kazoku` terpisah dari database Logto. Entitas utama: `accounts`/`web_sessions` untuk ZokuAccount dan sesi situs, `roles`/`account_roles` untuk staf, `members` untuk pengelolaan komunitas, `servers`/`whitelist_entries` untuk akses server, `support_grants` untuk hak launcher, `releases`/`artifacts`/`channels` untuk modpack dan aplikasi, `release_notes` untuk changelog bertipe `launcher` atau `modpack`, `jobs`/`outbox`/`request_results`, serta `audit_events`. Akun berdasarkan issuer+subject Logto; hak Support berdasarkan account ID dan tidak memberi akses server. Tidak ada foreign key dari ZokuAccount ke identitas game. Identitas Microsoft disimpan dalam penyimpanan rahasia lokal launcher sesuai alur resmi; nama offline disimpan dalam preferensi lokal. Data login game offline berada di berkas khusus host Minecraft dengan identitas bernama stabil, hash+salt, versi skema, status reset dan metadata percobaan. Whitelist memakai identitas game yang telah disetujui staf, tidak mengandalkan UUID offline yang bisa diklaim klien. Perubahan bisnis, audit dan outbox yang relevan tetap atomik di ZokuService. Changelog terikat ke ID rilis, versi, tanggal, bahasa, ringkasan dan isi; publikasi mengikuti kanal rilis agar tidak menampilkan catatan kandidat kepada pemain stabil. Sumber dasar: `Project/planning/07-DATA-AKSES.md`, `08-SERVER-MODPACK.md` dan keputusan terbaru pemilik proyek.

Kontrak v1 memakai JSON `snake_case`, ID buram, waktu UTC, `data` wrapper, halaman berkursor, `application/problem+json`, `Idempotency-Key` untuk perubahan bisnis, serta `ETag`/`If-Match` untuk konflik. Kelompok endpoint dari `Project/planning/06-KONTRAK-API.md`:

- Publik/pemain: `GET /public/launcher-releases`, `/public/downloads/{id}`, `/public/servers/{id}`, `/public/changelogs?kind=launcher|modpack&channel=stable`, `/public/changelogs/{release_id}`, `/me`, `/servers/{id}/active-release`, `/releases/{id}/manifest`, `POST /releases/{id}/download-links`. Launcher menampilkan versi aplikasi dan modpack beserta catatan yang cocok; keadaan kosong/gagal juga ditangani.
- Auth web: `/auth/login`, `/auth/register`, `/auth/recover`, `/auth/callback`, `/auth/session`, `/auth/logout`; launcher/CLI memakai device authorization Logto.
- Staf: `/staff/members`, `/staff/servers/{id}/whitelist`, `/staff/accounts/{id}/support-grants`, `/staff/releases`, `/staff/releases/{id}/changelog`, `/staff/channels/{id}/promotions`, `/staff/jobs`, `/staff/audit`, `/staff/discord`.
- Internal: `/internal/servers/{id}/whitelist`, `/internal/servers/{id}/applied-revision`, `/internal/servers/{id}/heartbeat` dengan identitas adapter; `livez`, `readyz`, `metrics` hanya pada jaringan operasi; `/updates/{target}/{arch}/{version}` sebagai feed pembaruan bertanda tangan khusus launcher GPUI; payload ditetapkan di F0.6, bukan format updater Tauri.

Tidak ada endpoint penautan akun game ke ZokuAccount atau verifikasi kata sandi ZokuAccount dari game. Mod login server memeriksa kata sandi game terhadap hash pada berkas lokal sebelum melepaskan pembatasan pemain. Tentukan format berkas, migrasi skema, rotasi/backup, protokol input aman, pembatasan percobaan dan prosedur reset di F0.5/F0.6. Browser memakai cookie sesi+CSRF; launcher/CLI bearer Logto; adapter whitelist memakai identitas mesin. Setiap endpoint staf memeriksa izin pada objek, bukan hanya akses ke panel.

## Urutan tugas dan bukti selesai

Setiap baris adalah unit kerja yang dapat ditinjau sendiri; kolom uji adalah bukti sebelum tugas ditandai selesai. Dependensi wajib disebut di kolom terakhir.

| ID | Tugas dan kriteria selesai | Uji | Dependensi |
|---|---|---|---|
| F0.1 | Pemilik proyek bertanggung jawab atas rilis. Catat akses offline, Support dan status retensi data. Operator cadangan, domain dan anggaran di luar F0 | Tinjau keputusan bersama pemilik | — |
| F0.2 | Kunci kombinasi Java/Minecraft/NeoForge, daftar mod, lisensi, sisi mod dan hash setelah dunia uji berhasil | Join, restart, join ulang pada staging | — |
| F0.3 | Buktikan akses API Microsoft/Minecraft memakai aplikasi sendiri; catat hasil pengajuan bila tertunda | Akun berhak dan tidak berhak memberi hasil berbeda | — |
| F0.4 | Jendela GPUI satu layar terbangun di Windows/Linux x64; kunci versi crate, periksa GPU, input, aksesibilitas, penyimpanan rahasia, Cargo dan kelayakan Blaze | Bangun, jalankan, uji navigasi keyboard, skala tampilan dan debug pada kedua OS | — |
| F0.5 | Prototipe mod login offline membuktikan registrasi kata sandi game terpisah, penyimpanan hash di berkas server, reservasi nama dan pembatasan sampai login | Uji nama diambil orang lain, salah kata sandi, batas percobaan, reset, restart, berkas rusak dan transport input | F0.1 |
| F0.6 | OpenAPI/manifest/schema, skema changelog dan format berkas autentikasi game disepakati | Validasi contoh respons, skema berkas dan versi lama | F0.1, F0.5 |
| F1.1 | Workspace/toolchain lokal terkunci; layanan DB, Logto, objek uji dan API hidup | Setup dari mesin bersih mengikuti README kerja | F0.6 |
| F1.2 | Migrasi akun, rilis, artefak, kanal, audit dan pekerjaan dapat diterapkan dari DB kosong | Migrasi naik dan baca ulang data contoh | F1.1 |
| F1.3 | API publik mengembalikan katalog kosong/tersedia; CLI staf dapat membuat, memvalidasi, promosi dan tarik rilis uji | Alur CLI→API→DB→API, tautan ditarik menghasilkan 410 | F1.2 |
| F1.4 | Draf website terhubung ke API dan menampilkan status memuat/kosong/tersedia/gagal | Navigasi keyboard dan unduh hash artefak uji | F1.3 |
| F2.1 | Pendaftaran, verifikasi email, pemulihan, login/logout Logto dan sesi per host berfungsi | Login ulang, sesi kedaluwarsa dan CSRF negatif | F1.2 |
| F2.2 | MFA, bootstrap admin, izin staf dan audit aktif | Pemain ditolak di panel/API; admin mengubah peran dan jejak audit terbaca | F2.1 |
| F2.3 | Member dan statusnya dapat dikelola lewat CLI serta satu layar panel | Perubahan bersaing menghasilkan konflik, audit cocok | F2.2 |
| F3.1 | Manifest tertandatangan, sumber berkas dan kanal rilis valid | Manifest/berkas rusak ditolak; versi lama tetap utuh | F0.2, F1.3 |
| F3.2 | UI GPUI mewajibkan ZokuAccount, lalu menyediakan pengaturan akun Microsoft atau nama offline yang independen; Java dan profil original siap | Ganti identitas game tanpa mengubah ZokuAccount/Support; akun game valid/invalid, Java salah dan logout diuji | F0.3, F0.4, F2.1 |
| F3.3 | Instalasi, jeda/lanjut, perbaikan, peluncuran dan pembaruan rilis kedua berjalan | Putus jaringan, hash salah, disk penuh, crash; data pemain utuh | F3.1, F3.2 |
| F3.4 | Adapter menerapkan whitelist; mod server mendaftarkan/login pemain offline dengan kata sandi game dan menahan pemain sampai berhasil; akun Microsoft tetap independen | Tambah/cabut, registrasi nama cadangan, login salah, peniruan nama, restart dan audit hasil | F0.5, F2.3, F3.3 |
| F4.1 | Panel publikasi/rollback rilis dan pekerjaan selesai | Kandidat→stable→rollback dengan dunia/manifest yang cocok | F3.4 |
| F4.2 | Support manual membuka pembuatan banyak profil kustom tanpa batas jumlah tetap; tiap profil punya mod tambahan sendiri; profil original dan mod inti tidak dapat dihapus | Buat beberapa profil, ubah/hapus satu kustom tanpa memengaruhi lainnya/original, mod konflik→fallback, hak kedaluwarsa tidak menghapus berkas | F2.2, F3.3 |
| F4.3 | Notifikasi Discord dan kontrol status/maintenance/sinkronisasi terbatas | Webhook gagal dapat diulang; hak operator negatif ditolak | F4.1 |
| F4.4 | Changelog launcher dan modpack dipublikasikan bersama rilis serta tampil di ZokuLauncher | Rilis kandidat/stabil, versi kosong, catatan modpack dan aplikasi berbeda, pembaruan catatan diuji | F3.3, F4.1 |
| F5.1 | CI membangun biner GPUI/installer Windows dan Linux bertanda tangan; feed pembaruan dan jalur pemulihan installer tersedia | Verifikasi tanda tangan, instalasi bersih, pembaruan dari versi lama, kegagalan unduh dan rollback installer | F4.1–F4.4 |
| F5.2 | Matriks penerimaan, beban, migrasi, pencadangan dan pemulihan lulus | Jalankan skenario wajib `Project/planning/10-PENGUJIAN.md` dan latihan restore terpisah | F5.1 |
| F6.1 | Infrastruktur produksi, DB/Logto, API, server, installer dan website terpasang berurutan | Uji luar jaringan dari unduh hingga bermain, cabut akses terkonfirmasi | F5.2 dan gerbang keputusan publik |
| F7.1 | Operator kedua dapat memantau, memperbarui dan memulihkan layanan | Latihan pemulihan dengan runbook dan bukti waktu/hasil | F6.1 |

## Risiko, gerbang, dan pertanyaan terbuka

1. **Identitas offline adalah gerbang F0.5, F3.4, dan F6.1.** Karena nama/UUID offline dapat dipilih klien, reservasi nama oleh staf sebelum pendaftaran pertama serta login kata sandi game wajib diuji. Berkas hash server perlu izin akses, penulisan atomik, cadangan, reset terotorisasi dan pengujian kebocoran log. Jika UI chat/perintah tidak aman untuk kata sandi, gunakan UI mod klien dan jalur terlindungi. Uji kebijakan akses offline terhadap ketentuan Minecraft sebelum publikasi.
2. Akses API game Microsoft dapat memerlukan proses persetujuan; F3.2 hanya selesai dengan bukti nyata, bukan simulasi. Sumber: `Project/planning/02-TAHAP-KERJA.md`.
3. Mod, NeoForge dan Java harus cocok; perubahan dunia bisa memerlukan restore bersama server, bukan sekadar rollback kanal. Sumber: `Project/planning/08-SERVER-MODPACK.md`, `12-OPERASI.md`.
4. Banyak profil kustom memerlukan batas sumber daya perangkat (ruang dan jumlah pekerjaan aktif), tetapi tidak ada kuota produk tetap. Uji pembaruan modpack dasar pada seluruh profil, pemisahan data, dan keamanan profil original.
5. GPUI memerlukan uji GPU, Wayland/X11 di Linux, dan MSVC/Windows SDK di Windows. Pengemasan serta updater perlu rancangan tersendiri; uji rilis lama dan pemulihan sebelum F6. Versi GPUI dikunci dan peningkatan versi diuji karena API masih berubah. Izin mirror mod, tanda tangan installer, domain, SMTP, kapasitas, retensi data dan operasi dibuktikan pada F0/F5. Sumber: [GPUI Linux](https://gpui.rs/docs/platforms/linux/), [GPUI Windows](https://gpui.rs/docs/platforms/windows/), `Project/planning/08-SERVER-MODPACK.md`, `11-DEPLOYMENT.md`.
6. Perpanjangan Support bulanan manual, tanpa menghapus profil kustom saat kedaluwarsa. Rincian transaksi dan kebijakan publik manfaat Support tetap terbuka; jangan mengaktifkan pembayaran otomatis. Sumber: `Project/docs/DECISIONS.md`, `Project/planning/07-DATA-AKSES.md`, `Project/planning/MAIN.md`.

Keputusan terbaru pemilik proyek menggantikan bagian dokumen sumber yang mengaitkan identitas game dengan ZokuAccount. F0.5 harus membuktikan keamanan login game offline sebelum F3.4 dan F6.1. Hal yang masih perlu dibuktikan lewat F0 adalah kecocokan versi game/mod dan transport masukan kata sandi; ini merupakan gerbang teknis, bukan keputusan produk yang diasumsikan.