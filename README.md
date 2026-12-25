# Kazoku

[Rencana dan keputusan terbaru](docs/RENCANA.md)

## Alur utama

1. Admin masuk **ZokuPanel**, buka **Modpack**, lalu unggah ZIP Minimal atau Regular. Setelah lolos pemeriksaan, versi langsung aktif. Pemain, rilis launcher, dan server juga diatur di sana.
2. Pemain membuka **ZokuWebsite** tanpa login, lalu mengunduh installer ZokuLauncher (bisa memilih folder) atau ZIP modpack.
3. Pemain membuka **ZokuLauncher**, masuk dengan Microsoft atau mengisi nama offline, klik **Unduh Instance**, lalu **Main Sekarang**.

4. Saat pertama masuk server, pemain membuat password untuk menjaga namanya. Lihat [zokuLoginSystem](docs/ZOKU-LOGIN-SYSTEM.md).

Lihat [format ZIP dan cara menyiapkan alur](docs/ALUR-UTAMA.md).

## Pasang di server

Untuk server Linux AMD64 (dicoba di Alpine). Satu installer memasang website, panel, API, worker, PostgreSQL, dan HTTPS di Docker.

Siapkan tiga domain yang mengarah ke server (misalnya `example.net`, `panel.example.net`, `api.example.net`), port 80 dan 443 yang terbuka (atau Cloudflare Tunnel), serta App Password Gmail untuk email pendaftaran. Lalu jalankan sebagai root:

~~~sh
apk add bash curl
~~~

~~~sh
curl -fsSL https://github.com/KazokuCommunity/app/releases/download/server-v0.3.3/install.sh | bash
~~~

Installer menampilkan layar bertahap: pemeriksaan server, domain, username dan nama database PostgreSQL, email, lalu ringkasan sebelum memasang. Setelah selesai, menunya membantu membuat admin pertama. Ketik `zokuManage` di server untuk melihat layanan, log, port, sumber daya, dan database, mengelola admin, mengubah konfigurasi, atau membuka database ke HeidiSQL di jaringan rumah. Ikuti [panduan server](docs/SETUP-SERVER-LOKAL.md) untuk cadangan, update, uninstall, dan penerbitan launcher.

## Mulai di Windows

Baca [panduan migrasi dan instalasi Windows](docs/WINDOWS.md) sebelum menghapus Linux. Panduan mencakup data yang perlu disalin terpisah, alat tiap komponen, build dan pemecahan masalah. Buka Windows PowerShell 5.1 x64 atau PowerShell 7.3+ dari akar proyek. Lihat [status Windows](docs/STATUS-WINDOWS.md) dan [ringkasan serah terima](docs/RINGKASAN-KAZOKU.md).

~~~powershell
.\ops\windows.ps1 doctor
.\ops\windows.ps1 launcher-local
~~~

## Peta proyek

| Folder | Isi |
|---|---|
| kazoku-website | Website publik dengan TypeScript dan Vite |
| zoku-panel | Panel staf Svelte |
| zoku-launcher | Aplikasi desktop GPUI dan Rust |
| zoku-service | API, worker, CLI, migrasi Go dan mod Java di integrations/neoforge |
| contracts | OpenAPI, skema dan contoh data |
| ops | Skrip pengembangan, lab, installer dan staging |
| docs | Rencana, status implementasi dan panduan operasi |
| docs/design/launcher-reference | Acuan visual ZokuLauncher, termasuk sistem desain, contoh HTML, dan ilustrasi |

Aset yang dipakai saat build launcher ada di `zoku-launcher/assets`. Hasil build dan alat lokal berada di `ops/build`, dengan executable Go di `bin`, alat portabel di `tools`, serta data dan log pengujian di `qa`.

## Pengembangan lokal

ZokuAccount memakai PostgreSQL dan autentikasi dari ZokuService. Gunakan [panduan ZokuAccount](docs/ZOKUACCOUNT.md) untuk migrasi, pendaftaran, login perangkat, penyiapan staf, dan konfigurasi SMTP.

Di Linux, jalankan `sh ops/local.sh launcher-local` setelah [persiapan F3](docs/F3.md) untuk mencoba profil tanpa akun. Lihat [daftar pekerjaan tersisa](docs/BELUM-TERSEDIA.md) sebelum merilis.

Mulai dari [panduan F1](docs/F1.md) untuk menjalankan website, API, worker dan latihan rilis lokal.

- [Rencana implementasi](docs/PLAN.md)
- [Hasil dan prasyarat F0](docs/F0.md)
- [ZokuAccount dan ZokuPanel F2](docs/F2.md)
- [ZokuLauncher dan modpack F3](docs/F3.md)
- [Profil kustom, Support, changelog dan operasi F4](docs/F4.md)
- [Installer, staging dan pemulihan F5–F7](docs/OPERASI.md)
- [Kontrak HTTP](contracts/openapi.yaml)
