# Kazoku

## Alur utama

1. Staf masuk **ZokuPanel**, buka **Modpack**, lalu unggah satu ZIP. Setelah worker selesai memeriksa dan menandatangani arsip, versi langsung aktif. Kelola akun di **Manajemen User**.
2. Pemain masuk **ZokuWebsite**, pilih installer ZokuLauncher untuk sistem operasinya, lalu jalankan installer.
3. Pemain masuk **ZokuLauncher** dengan ZokuAccount, pilih akun Minecraft atau nama offline, klik **Unduh Instance**, lalu **Main Sekarang**.

Lihat [format ZIP dan cara menyiapkan alur](docs/ALUR-UTAMA.md).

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

### Instal cepat di server Linux AMD64

Jalankan di server yang akan memakai Zoku. Installer dari GitHub akan mengunduh paket, memeriksa checksum, lalu meminta pilihan komponen dan domain.

~~~bash
curl -fsSL https://github.com/KazokuCommunity/app/releases/download/server-v0.0.7/install.sh | bash
~~~

Jalankan dari terminal dengan akun yang memiliki akses Docker. Siapkan PostgreSQL jika memasang ZokuService. Modpack dan installer Windows disimpan di disk server. Ikuti [panduan setup server](docs/SETUP-SERVER-LOKAL.md) untuk DNS, pendaftaran akun, dan penerbitan launcher.

ZokuAccount memakai PostgreSQL dan autentikasi dari ZokuService. Gunakan [panduan ZokuAccount](docs/ZOKUACCOUNT.md) untuk migrasi, pendaftaran, login perangkat, penyiapan staf, dan konfigurasi SMTP.

Di Linux, jalankan `sh ops/local.sh launcher-local` setelah [persiapan F3](docs/F3.md) untuk mencoba profil tanpa Logto. Lihat [daftar pekerjaan tersisa](docs/BELUM-TERSEDIA.md) sebelum merilis.

Mulai dari [panduan F1](docs/F1.md) untuk menjalankan website, API, worker dan latihan rilis lokal.

- [Rencana implementasi](docs/PLAN.md)
- [Hasil dan prasyarat F0](docs/F0.md)
- [ZokuAccount, ZokuPanel dan pengelolaan anggota F2](docs/F2.md)
- [ZokuLauncher, modpack dan whitelist F3](docs/F3.md)
- [Profil kustom, Support, changelog dan operasi F4](docs/F4.md)
- [Installer, staging dan pemulihan F5–F7](docs/OPERASI.md)
- [Kontrak HTTP](contracts/openapi.yaml)
