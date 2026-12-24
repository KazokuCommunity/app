# Pasang Zoku di server

Panduan ini memakai [installer server dari GitHub Releases](https://github.com/KazokuCommunity/app/releases) untuk Linux AMD64. Satu perintah memasang website, panel, API, worker, PostgreSQL, dan HTTPS (Caddy) di Docker pada satu server.

## Yang perlu disiapkan

- Server Linux x86_64 dengan akses root. Panduan memakai Alpine; distro lain perlu Docker dan Docker Compose v2 yang sudah terpasang.
- Tiga nama domain yang mengarah ke IP server, misalnya **example.net**, **panel.example.net**, dan **api.example.net**.
- Port TCP 80 dan 443 terbuka, supaya Caddy bisa mengambil sertifikat HTTPS sendiri.
- Akun Gmail atau Google Workspace dengan **App Password** (perlu verifikasi dua langkah). Tanpa email pengirim, tidak ada yang bisa mendaftar, termasuk admin pertama.

## 1. Pasang

Di Alpine, pasang dulu bash dan curl karena belum ada bawaan:

~~~sh
apk add bash curl
~~~

Lalu jalankan installer:

~~~sh
curl -fsSL https://github.com/KazokuCommunity/app/releases/download/server-v0.2.0/install.sh | bash
~~~

| Pertanyaan installer | Jawaban untuk satu server |
|---|---|
| Pasang ZokuWebsite, ZokuPanel, ZokuService | **y** ketiganya |
| Domain ketiga layanan | domain Anda; panel dan api sudah diisikan dari domain website |
| Pasang PostgreSQL di server ini | **y** (kata sandinya dibuat otomatis) |
| Atur email pengirim sekarang | **y**, lalu email dan App Password (tidak tampil saat diketik) |
| Pakai sertifikat TLS yang sudah ada | **n** |
| Lanjutkan | **y** |

Di Alpine yang belum punya Docker, installer menawarkan memasangnya lewat `apk`. Repositori **community** harus aktif di `/etc/apk/repositories`.

Untuk menyimpan konfigurasi tanpa menyalakan apa pun:

~~~sh
curl -fsSL https://github.com/KazokuCommunity/app/releases/download/server-v0.2.0/install.sh | bash -s -- --configure-only
~~~

Menjalankan **bash install.sh** dari folder paket melanjutkan dari konfigurasi yang sama.

| Lokasi | Isi |
|---|---|
| `/opt/zoku/server-v0.2.0` | paket (akun biasa: `~/.local/share/zoku-server/`) |
| `~/.config/zoku-install` | konfigurasi, kata sandi, dan folder **storage** (modpack dan installer launcher) |
| volume Docker `zoku-install_database` | database PostgreSQL bawaan |

## 2. Buat admin pertama

1. Buka **https://example.net/auth/register**, buat akun, lalu klik tautan verifikasi yang masuk ke email.
2. Di server, jadikan akun itu admin. Ganti **NAMA_AKUN** dengan nama pengguna tadi.

~~~sh
~/.config/zoku-install/zoku-compose exec api /bin-kazoku/zokuservice bootstrap NAMA_AKUN
~/.config/zoku-install/zoku-compose exec api /bin-kazoku/zokuservice enroll-staff NAMA_AKUN
~~~

3. Perintah kedua mencetak kunci rahasia. Masukkan sebagai **kunci penyiapan** di aplikasi autentikator (berbasis waktu).
4. Buka **https://panel.example.net/auth/login** dan masuk dengan nama pengguna, kata sandi, dan kode enam digit.

## 3. Isi lewat Panel

- **Modpack**: unggah satu ZIP ([format](ALUR-UTAMA.md)). Versi langsung aktif setelah worker memeriksanya.
- **Rilis launcher & server → Sambungan launcher**: alamat server Minecraft (untuk status dan jumlah pemain) dan link undangan Discord. Langsung berlaku.
- **Manajemen User**: akun, peran, dan sesi.

Jika kolom Panel kosong, API memakai **GAME_STATUS_ADDR** dan **DISCORD_INVITE** dari `api.env`.

## 4. Perintah sehari-hari

`~/.config/zoku-install/zoku-compose` adalah `docker compose` yang sudah diisi berkas-berkas instalasi Anda.

~~~sh
~/.config/zoku-install/zoku-compose ps
~~~

~~~sh
~/.config/zoku-install/zoku-compose logs --tail=80 api worker edge
~~~

Terapkan perubahan `api.env` (misalnya SMTP):

~~~sh
~/.config/zoku-install/zoku-compose up -d --force-recreate api
~~~

Periksa kesiapan API; **204** berarti database tersambung:

~~~sh
curl -o /dev/null -w '%{http_code}\n' http://127.0.0.1:8080/readyz
~~~

## 5. Cadangkan dan pulihkan

Simpan database dan folder konfigurasi bersama-sama. Keduanya berisi data akun dan kata sandi, jadi jangan ditaruh di tempat umum.

~~~sh
~/.config/zoku-install/zoku-compose exec -T db pg_dump -U zoku -Fc zoku > zoku.dump
tar -czf zoku-config.tar.gz -C ~/.config zoku-install
~~~

Pemulihan database menimpa isi yang sekarang. Hentikan API dan worker dulu:

~~~sh
~/.config/zoku-install/zoku-compose stop api worker
~/.config/zoku-install/zoku-compose exec -T db pg_restore -U zoku -d zoku --clean --if-exists --single-transaction < zoku.dump
~/.config/zoku-install/zoku-compose start api worker
~~~

Jangan menjalankan `zoku-compose down -v`: opsi **-v** menghapus database.

## 6. Update dan uninstall

Jalankan update dari akun Linux yang memasang Zoku. Gunakan **ZOKU_INSTALL_CONFIG_DIR** yang sama jika saat instalasi memakai lokasi khusus.

~~~sh
curl -fsSL https://github.com/KazokuCommunity/app/releases/download/server-v0.2.0/update.sh | bash
~~~

Update memeriksa SHA-256 paket, memakai kembali **compose.env**, Caddyfile, database, dan direktori penyimpanan. Setelah API siap dan container berjalan stabil, updater menghapus direktori versi paket sebelumnya. Konfigurasi Cloudflare Tunnel yang sudah ada tetap dipakai. Siapkan cadangan database sebelum update yang membawa migrasi baru. Jika container baru gagal, updater mencoba menjalankan kembali paket lama. Migrasi database yang sempat berjalan tetap berlaku.

Tambahkan **--smtp** untuk mengaktifkan verifikasi email dan reset kata sandi. Updater membaca nama file **API_ENV** dari **compose.env**, menyembunyikan App Password saat diketik, dan membuat ulang API. Jika API gagal memuat konfigurasi, updater memulihkan file sebelumnya.

~~~sh
curl -fsSL https://github.com/KazokuCommunity/app/releases/download/server-v0.2.0/update.sh | bash -s -- --smtp
~~~

Untuk melepas layanan, jalankan dari terminal interaktif dan ketik **hapus** ketika diminta.

~~~sh
curl -fsSL https://github.com/KazokuCommunity/app/releases/download/server-v0.2.0/uninstall.sh | bash
~~~

Uninstall menghentikan dan menghapus container project **zoku-install** beserta direktori paket aktif. Database PostgreSQL, modpack, konfigurasi, volume Caddy, dan konfigurasi Cloudflare tetap tersedia untuk pemulihan. Setelah uninstall, pemasangan versi yang sama dapat memakai konfigurasi yang tersimpan. Gunakan **update.sh** untuk pindah ke versi lebih baru.

## 7. Pilihan lain

### PostgreSQL sendiri

Jawab **n** pada pertanyaan PostgreSQL, lalu masukkan alamatnya. Buat database dan role khusus lebih dulu:

~~~sql
CREATE ROLE zoku LOGIN;
\password zoku
CREATE DATABASE zoku OWNER zoku;
REVOKE CONNECT ON DATABASE zoku FROM PUBLIC;
~~~

Contoh alamat untuk PostgreSQL di server yang sama: `postgres://zoku:KATA_SANDI@127.0.0.1:5432/zoku?sslmode=disable`. Untuk database di host lain, pakai TLS terverifikasi.

### Sertifikat TLS sendiri

Jawab **y** pada pertanyaan sertifikat dan berikan folder berisi **fullchain.pem** dan **privkey.pem** yang mencakup ketiga domain. Ini dibutuhkan bila server hanya dijangkau lewat LAN atau berada di belakang terminasi TLS tertentu.

### Server tanpa akses ke GitHub

Salin arsip dan berkas SHA-256 dari rilis, lalu:

~~~sh
sha256sum -c zoku-server-linux-amd64.tar.gz.sha256
mkdir -p /srv/zoku
tar -xzf zoku-server-linux-amd64.tar.gz -C /srv/zoku
bash /srv/zoku/install.sh
~~~

Updater pada bagian 6 hanya mengelola paket yang dipasang lewat perintah di bagian 1.

### Instalasi lama

Penyimpanan S3 tidak didukung lagi. Sebelum update, salin objek bucket ke folder **storage** dengan struktur key yang sama, lalu isi **ZOKU_STORAGE_HOST_DIR** di **compose.env** serta **ZOKU_STORAGE_DIR=/storage** di **api.env** dan **worker.env**. Baris **RELEASE_**, **UPDATE_**, dan **SIGNATURE_DIR** boleh dibiarkan karena tidak dibaca lagi.

## 8. Build installer Windows untuk server ini

Pada Windows, buka checkout repo yang berisi **Cargo.lock** dan **ops/installer/windows.iss**. Pasang Rust MSVC, build tools, dan Inno Setup. Pakai Launcher **0.0.3** atau lebih baru untuk modpack yang diunduh langsung dari ZokuService.

~~~powershell
$env:ZOKU_API_ORIGIN = 'https://api.zoku.example.net'
Remove-Item Env:ZOKU_OBJECT_ORIGIN, Env:ZOKU_BUCKET -ErrorAction SilentlyContinue

cargo +1.93.1-x86_64-pc-windows-msvc build --release --locked --manifest-path zoku-launcher/Cargo.toml
if ($LASTEXITCODE -ne 0) { throw 'Build launcher gagal' }

$iscc = "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
if (!(Test-Path -LiteralPath $iscc)) {
    $iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
}
& $iscc '/DVersion=0.0.3' 'ops/installer/windows.iss'
if ($LASTEXITCODE -ne 0) { throw 'Build installer gagal' }

Get-FileHash -Algorithm SHA256 'out/ZokuLauncher-windows-x86_64.exe'
~~~

Hasilnya **out/ZokuLauncher-windows-x86_64.exe**. Salin ke server melalui kanal transfer yang biasa kamu gunakan. Installer ini tidak memakai tanda tangan penerbit Windows (Authenticode), jadi Windows bisa menampilkan peringatan. [Panduan operasi installer](OPERASI.md)

## 9. Unggah, validasi, lalu terbitkan installer

Di server, tetapkan lokasi installer yang sudah disalin. Cocokkan SHA-256 dengan hasil build Windows.

Jalankan di server: CLI menghubungi API lewat **127.0.0.1:8080**. Perintahnya butuh **jq** (Alpine: `apk add jq`).

~~~sh
cd "$(cat ~/.config/zoku-install/install-root)"
INSTALLER="$HOME/ZokuLauncher-windows-x86_64.exe"
VERSION=0.0.3
sha256sum "$INSTALLER"

./ops/build/bin/zoku auth login
~~~

Buka URL yang ditampilkan CLI dan masukkan nama pengguna staf, kata sandi, kode perangkat, dan kode dari autentikator. Jika baru saja memakai kode autentikator untuk panel, tunggu kode berikutnya sebelum login CLI.

Jalankan **create** satu kali per versi. Simpan ID yang dihasilkan agar upload yang gagal bisa diulang tanpa membuat versi baru.

~~~sh
RELEASE_ID=$(./ops/build/bin/zoku release create \
  --target windows-x86_64 --version "$VERSION" --notes 'Installer Windows x64' \
  | jq -er '.id')

./ops/build/bin/zoku release upload "$RELEASE_ID" \
  --target windows-x86_64 --version "$VERSION" --file "$INSTALLER"

JOB_ID=$(./ops/build/bin/zoku release validate "$RELEASE_ID" | jq -er '.job_id')
./ops/build/bin/zoku job show "$JOB_ID"
~~~

Ulangi **job show** sampai **state** bernilai **done**. Worker mencocokkan ukuran dan SHA-256 objek.

Di ZokuPanel, buka **Rilis launcher & server**. Pilih kandidat Windows dengan versi yang sesuai dan status **ready**. Isi alasan audit, ringkasan, dan catatan, lalu klik **Simpan catatan**. Pilih kandidat kembali dan klik **Terbitkan**. Pada paket staging, promosi yang didokumentasikan berjalan melalui panel. Perintah CLI **release promote** pada endpoint lama ditolak dalam mode ini.

## 10. Tes sebagai pemain

1. Di Windows lain, buka ZokuWebsite. Tanpa login, klik **Unduh berkas uji · Windows 64-bit** pada kanal staging. Uji juga **Unduh Modpack (ZIP)** setelah modpack diunggah.
2. Cocokkan SHA-256 unduhan dengan nilai yang tampil di website.
3. Jalankan installer dan buka launcher. Isi nama offline atau masuk dengan Microsoft. Untuk uji unduh instance, unggah modpack ZIP yang cocok dari tab **Modpack** terlebih dahulu. Launcher memasang Java, Minecraft, dan NeoForge sendiri; sediakan sekitar 1 GB kuota dan ruang disk sesuai [panduan alur utama](ALUR-UTAMA.md).

| Gejala | Periksa |
|---|---|
| Daftar mengembalikan 403 | Buka halaman dari hostname Website yang sama persis dengan **WEB_ORIGIN**, termasuk HTTPS. |
| Panel kembali ke login | Cocokkan **PANEL_ORIGIN**, peran, waktu server dan perangkat, serta kode autentikator yang masih baru. |
| API gagal siap | Periksa DATABASE_URL, hasil migrasi, lokasi dan izin tulis folder storage. |
| Daftar unduhan masih kosong | Pastikan worker menghasilkan **done**, kandidat **ready**, dan panel sudah menerbitkannya ke kanal stabil. |
| Launcher menghubungi localhost atau menolak host unduhan | Bangun ulang installer versi minimal **0.0.3** dengan **ZOKU_API_ORIGIN** sesuai domain API. |

## Status pengujian

Diuji 24 Desember 2026 pada Alpine 3.17 di WSL 2 dengan Docker 20.10 dan sertifikat buatan sendiri: pemasangan, pendaftaran, login staf, unggah dan unduh modpack, penerbitan installer lewat CLI dan Panel, mulai ulang Docker, cadangan dan pemulihan database, serta update paket.

Belum diuji: domain asli dengan sertifikat otomatis, pengiriman email Gmail, layanan menyala sendiri setelah server di-reboot (OpenRC), dan firewall.
