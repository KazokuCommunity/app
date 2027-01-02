# Pasang Zoku di server

Panduan ini memakai [installer server](https://github.com/KazokuCommunity/get/releases) untuk Linux AMD64. Satu perintah memasang website, panel, API, worker, PostgreSQL, dan HTTPS (Caddy) di Docker pada satu server.

## Yang perlu disiapkan

- Server Linux x86_64 dengan akses root. Panduan memakai Alpine; distro lain perlu Docker dan Docker Compose v2 yang sudah terpasang.
- Tiga nama domain yang mengarah ke IP server, misalnya **example.net**, **panel.example.net**, dan **api.example.net**.
- Salah satu: port TCP 80 dan 443 terbuka supaya Caddy bisa mengambil sertifikat HTTPS sendiri, atau **Cloudflare Tunnel** yang sudah tersambung ke server.
- Akun Gmail atau Google Workspace dengan **App Password** (perlu verifikasi dua langkah). Akunnya harus benar-benar ada. Tanpa email pengirim, pemain tidak bisa mendaftar atau masuk di website.

## 1. Pasang

Di Alpine, pasang dulu bash dan curl karena belum ada bawaan:

~~~sh
apk add bash curl
~~~

Lalu jalankan installer:

~~~sh
curl -fsSL https://get.zokuy.net/install.sh | bash
~~~

Installer menampilkan layar bertahap. Pilih dengan panah lalu Enter; tidak ada yang diubah sebelum Anda menyetujui ringkasannya.

| Langkah | Isi untuk satu server |
|---|---|
| Server | hanya informasi: RAM, ruang disk, Docker, dan port 80/443 |
| Layanan | **Semuanya** |
| Domain | domain Anda; panel dan api sudah diisikan. Alamat DNS-nya ikut diperiksa |
| Database | **Ya** untuk memasang PostgreSQL, lalu **username** dan **nama database**. Kata sandinya dibuat otomatis. Pilih **Ya** untuk jaringan rumah bila ingin memakai HeidiSQL |
| Email | alamat Gmail dan App Password (tidak tampil saat diketik). Keduanya langsung dicoba ke Gmail |
| HTTPS | **Sertifikat otomatis** bila server punya IP publik, atau **Cloudflare Tunnel** ([isiannya](#cloudflare-tunnel)) |
| Ringkasan | **Ya** untuk memasang |

Kalau layar bertahap tidak cocok dengan terminal Anda, jalankan dengan `ZOKU_PLAIN=1` untuk pertanyaan baris biasa.

Di Alpine yang belum punya Docker, installer menawarkan memasangnya lewat `apk`. Repositori **community** harus aktif di `/etc/apk/repositories`.

Untuk menyimpan konfigurasi tanpa menyalakan apa pun:

~~~sh
curl -fsSL https://get.zokuy.net/install.sh | bash -s -- --configure-only
~~~

Menjalankan **bash install.sh** lagi dari folder paket membuka menu: zokuManage, admin, nyalakan ulang, dan copot pemasangan. Bila server masih menyimpan pemasangan versi lain, installer menawarkan memperbarui atau menghapusnya dulu.

| Lokasi | Isi |
|---|---|
| `/opt/zoku/server-vX.Y.Z` | paket (akun biasa: `~/.local/share/zoku-server/`) |
| `~/.config/zoku-install` | konfigurasi, kata sandi, dan folder **storage** (modpack dan installer launcher) |
| volume Docker `zoku-install_database` | database PostgreSQL bawaan |

## 2. Buat admin pertama

1. Di menu installer, pilih **Buat atau kelola admin**. Kalau installer sudah ditutup, ketik `zokuManage admin`.
2. Tekan **t**, lalu isi nama pengguna, email, dan kata sandi. Tidak perlu verifikasi email. Akun yang sudah terdaftar di website cukup diisi nama penggunanya.
3. Masukkan kunci yang tampil sebagai **kunci penyiapan** di aplikasi autentikator (berbasis waktu).
4. Buka **https://panel.example.net/auth/login** dan masuk dengan nama pengguna, kata sandi, dan kode enam digit.

Admin berikutnya dibuat dengan cara yang sama. Di halaman itu juga ada kunci autentikator baru (**g**), kata sandi baru (**p**), dan cabut akses (**x**).

## 3. Isi lewat Panel

Halaman **Ringkasan** menandai yang belum selesai:

- **Modpack**: unggah ZIP Minimal, Regular, dan High End ([format](ALUR-UTAMA.md)).
- **Rilis launcher**: unggah lalu terbitkan installer.
- **Server**: alamat server Minecraft dan undangan Discord.
- **Pemain**: token untuk menyambungkan [zokuLoginSystem](ZOKU-LOGIN-SYSTEM.md) di server Minecraft.

Jika kolom di halaman **Server** kosong, API memakai **GAME_STATUS_ADDR** dan **DISCORD_INVITE** dari `api.env`.

## 4. Kelola server dengan zokuManage

Ketik ini di terminal server, dari akun yang memasang Zoku:

~~~sh
zokuManage
~~~

| Halaman | Isi |
|---|---|
| Layanan | status container Docker dan layanan sistem, pemakaian CPU dan RAM; nyalakan, matikan, mulai ulang |
| Log | log yang terus berjalan, dengan saringan kata |
| Port | port yang menerima koneksi, programnya, dan apakah bisa dijangkau dari jaringan |
| Sumber daya | CPU, RAM, swap, disk, jaringan, dan container terberat |
| Database | isi tabel, SQL, cadangan dan pemulihan, login database, akses jaringan rumah |
| Admin | buat admin, kunci autentikator, kata sandi, cabut akses |
| Konfigurasi | semua isian installer dan pengaturan lain |

Tekan **?** untuk daftar tombol. SQL berjalan dalam mode baca; **F2** mengizinkan perubahan. Untuk cadangan terjadwal, jalankan `zokuManage backup` lewat cron.

### Mengubah konfigurasi

Buka halaman **Konfigurasi** (atau `zokuManage config`), pilih baris, lalu tekan Enter.

- **Layanan, domain, HTTPS, dan email** dikumpulkan dulu. Tekan **s** untuk menerapkannya sekaligus, atau **z** untuk membatalkan. Kalau layanan gagal menyala, pengaturan lama dikembalikan.
- **Komunitas dan database** langsung berlaku: alamat server Minecraft, undangan Discord, pesan pemeliharaan, kata sandi database, port dan jaringan HeidiSQL.
- Nama dan pengguna database bawaan hanya ditampilkan. Database di server lain bisa diganti alamatnya; isinya tidak ikut dipindah.
- Mengganti **domain API** membuat launcher dan mod yang sudah dibagikan tidak tersambung lagi, jadi keduanya harus dibuat ulang.

### CurseForge di launcher

Tanpa langkah ini, Pustaka di launcher tetap berjalan dengan Modrinth saja.

1. Masuk ke [console.curseforge.com](https://console.curseforge.com), buat akun organisasi, lalu salin kuncinya dari menu **API Keys**.
2. Di server, jalankan `zokuManage`, buka **Pengaturan → CurseForge di launcher → Kunci API**, tempel kuncinya, lalu tekan `s`.

Kunci disimpan sebagai `CURSEFORGE_API_KEY` di `api.env` dan tidak pernah dikirim ke launcher. Pencarian yang sama disimpan 10 menit supaya kuotanya hemat.

### HeidiSQL dari jaringan rumah

Di halaman **Database**, tekan **l** lalu Enter (atau jalankan `zokuManage lan on`). Halaman itu menampilkan semua login database. **v** memperlihatkan kata sandi, dan **g** membuat yang baru untuk HeidiSQL.

Kolom **Databases** di HeidiSQL wajib diisi nama database. Kalau kosong, muncul `database "heidisql" does not exist`.

- Database sendiri tetap tertutup. Sebuah penerus menerima koneksi hanya dari jaringan rumah yang terdeteksi, lalu meneruskannya.
- Akun `heidisql` bisa melihat dan mengubah isi tabel serta membuat tabel sendiri. Akun itu tidak bisa menghapus atau mengubah struktur tabel aplikasi.
- Isinya tidak dienkripsi di jaringan rumah. Jangan meneruskan port ini di router.
- Beri server alamat IP tetap di router, supaya kolom Host di HeidiSQL tidak berubah.
- `zokuManage lan off` menutup akses dan memutus sesi yang ada.

### Perintah lain

`~/.config/zoku-install/zoku-compose` adalah `docker compose` yang sudah diisi berkas-berkas instalasi Anda.

~~~sh
~/.config/zoku-install/zoku-compose ps
~~~

~~~sh
~/.config/zoku-install/zoku-compose logs --tail=80 api worker edge
~~~

Terapkan perubahan `api.env` yang diedit langsung:

~~~sh
~/.config/zoku-install/zoku-compose up -d --force-recreate api
~~~

Periksa kesiapan API; **204** berarti database tersambung:

~~~sh
curl -o /dev/null -w '%{http_code}\n' http://127.0.0.1:8080/readyz
~~~

## 5. Cadangkan dan pulihkan

Cara termudah lewat **zokuManage**, halaman **Database**: **b** membuat cadangan di `~/.config/zoku-install/backups`, **p** memulihkannya dan lebih dulu membuat cadangan pengaman. Salin cadangan ke komputer lain. Langkah manualnya:

Simpan database dan folder konfigurasi bersama-sama. Keduanya berisi data akun dan kata sandi, jadi jangan ditaruh di tempat umum.

~~~sh
~/.config/zoku-install/zoku-compose exec -T db sh -c 'pg_dump -U "$POSTGRES_USER" -Fc --no-acl "$POSTGRES_DB"' > zoku.dump
tar -czf zoku-config.tar.gz -C ~/.config zoku-install
~~~

Pemulihan database menimpa isi yang sekarang. Hentikan API dan worker dulu:

~~~sh
~/.config/zoku-install/zoku-compose stop api worker
~/.config/zoku-install/zoku-compose exec -T db sh -c 'pg_restore -U "$POSTGRES_USER" -d "$POSTGRES_DB" --clean --if-exists --no-acl --single-transaction' < zoku.dump
~/.config/zoku-install/zoku-compose start api worker
~~~

Jangan menjalankan `zoku-compose down -v`: opsi **-v** menghapus database.

## 6. Update dan uninstall

Jalankan update dari akun Linux yang memasang Zoku. Gunakan **ZOKU_INSTALL_CONFIG_DIR** yang sama jika saat instalasi memakai lokasi khusus.

~~~sh
curl -fsSL https://get.zokuy.net/update.sh | bash
~~~

Update memeriksa SHA-256 paket, memakai kembali **compose.env**, Caddyfile, database, dan direktori penyimpanan. Setelah API siap dan container berjalan stabil, updater menghapus direktori versi paket sebelumnya. Konfigurasi Cloudflare Tunnel yang sudah ada tetap dipakai. Siapkan cadangan database sebelum update yang membawa migrasi baru. Jika container baru gagal, updater mencoba menjalankan kembali paket lama. Migrasi database yang sempat berjalan tetap berlaku.

Email bisa diganti di **zokuManage**, halaman **Konfigurasi**. Tanpa layar, tambahkan **--smtp** untuk mengaktifkan verifikasi email dan reset kata sandi. Updater membaca nama file **API_ENV** dari **compose.env**, menyembunyikan App Password saat diketik, dan membuat ulang API. Jika API gagal memuat konfigurasi, updater memulihkan file sebelumnya.

~~~sh
curl -fsSL https://get.zokuy.net/update.sh | bash -s -- --smtp
~~~

Untuk mencopot Zoku:

~~~sh
curl -fsSL https://get.zokuy.net/uninstall.sh | bash
~~~

| Pilihan | Yang terjadi |
|---|---|
| 1. Lepas layanan, simpan data | container dan perintah zokuManage dihapus. Database, modpack, installer launcher, konfigurasi, dan paket installer tetap ada. Jalankan `install.sh` lagi untuk menyalakannya |
| 2. Hapus semua data | semuanya dihapus, **termasuk database, modpack, dan folder backups**. Perlu mengetik `HAPUS SEMUA`. Salin dulu cadangan yang masih diperlukan |

Docker beserta image-nya, Cloudflare Tunnel, container lain, dan database di server lain tidak disentuh. Tanpa pertanyaan: tambahkan `-s -- --simpan --yes` atau `-s -- --hapus-semua --yes`.

## 7. Pilihan lain

### Cloudflare Tunnel

Pilih **Cloudflare Tunnel** di langkah HTTPS. Caddy lalu melayani HTTP biasa di port lokal (bawaan 80), dan HTTPS diurus Cloudflare. Router tidak perlu meneruskan port apa pun.

Di dashboard Cloudflare, buka Tunnel Anda, lalu tambahkan tiga **Public Hostname**:

| Hostname | Type | URL |
|---|---|---|
| example.net | HTTP | localhost:80 |
| panel.example.net | HTTP | localhost:80 |
| api.example.net | HTTP | localhost:80 |

- Pilih **HTTP**, bukan HTTPS, dan biarkan **HTTP Host Header** kosong. Zoku membedakan ketiga layanan dari nama domainnya.
- Isian ini bisa dilihat lagi dari menu installer, **Lihat isian Cloudflare Tunnel**, dan diubah di zokuManage, halaman **Konfigurasi**.
- Domain API tidak boleh diberi tantangan (Under Attack Mode, Bot Fight Mode, Managed Challenge). Launcher dan server Minecraft bukan browser, jadi tidak bisa melewatinya.
- Bila cloudflared berjalan di Docker atau komputer lain, jawab **Tidak** pada pertanyaannya. Caddy lalu menerima koneksi dari jaringan, dan URL di atas memakai IP server.
- Cloudflare menolak kiriman di atas 100 MB. Panel mengirim modpack per 24 MiB, jadi ZIP sampai 1 GiB tetap bisa diunggah. Installer launcher harus di bawah 100 MB.

### PostgreSQL sendiri

Jawab **Tidak** pada pertanyaan PostgreSQL. Installer menanyakan alamat (`host:port`), username, nama database, dan kata sandinya. Buat database dan role khusus lebih dulu:

~~~sql
CREATE ROLE zoku LOGIN;
\password zoku
CREATE DATABASE zoku OWNER zoku;
REVOKE CONNECT ON DATABASE zoku FROM PUBLIC;
~~~

Untuk database di komputer lain, installer mewajibkan TLS dengan sertifikat yang bisa diperiksa (`sslmode=verify-full`).

### Sertifikat TLS sendiri

Pilih **Sertifikat sendiri** di langkah HTTPS dan berikan folder berisi **fullchain.pem** dan **privkey.pem** yang mencakup ketiga domain. Ini dibutuhkan bila server hanya dijangkau lewat LAN atau berada di belakang terminasi TLS tertentu.

### Server tanpa akses ke GitHub

Salin arsip dan berkas SHA-256 dari rilis, lalu:

~~~sh
sha256sum -c zoku-server-linux-amd64.tar.gz.sha256
mkdir -p /srv/zoku
tar -xzf zoku-server-linux-amd64.tar.gz -C /srv/zoku
bash /srv/zoku/install.sh
~~~

Updater pada bagian 6 hanya mengelola paket yang dipasang lewat perintah di bagian 1.

## Penyimpanan rilis di S3

Disk lokal adalah pilihan bawaan. Pada instalasi yang sudah berjalan, terapkan update server, buka **zokuManage → Konfigurasi → Penyimpanan rilis S3**, isi endpoint, bucket, region, dan kredensial, lalu tekan **s** untuk menerapkan. zokuManage menyimpan konfigurasi API dan worker serta memulai ulang layanan yang berubah. Database, folder data, dan rilis yang sudah ada tetap memakai instalasi yang sama.

Di **Panel → Sambungan → Penyimpanan rilis**, klik **Uji bucket**. Bagian ini juga bisa menjeda pilihan S3 untuk unggahan baru. Unduhan dan antrean yang sudah diterima tetap memakai penyimpanan semula. Uji bucket memerlukan izin untuk mengecek keberadaan bucket, selain izin baca dan unggah untuk pemakaian biasa.

Untuk pemasangan yang masih memakai server 0.4.2 atau konfigurasi dari terminal, isi variabel berikut di **api.env** dan **worker.env**:

| Variabel | Isi |
|---|---|
| `ZOKU_S3_ENDPOINT` | Origin HTTPS layanan penyimpanan, tanpa nama bucket di path |
| `ZOKU_S3_BUCKET` | Nama bucket yang sudah dibuat |
| `ZOKU_S3_ACCESS_KEY`, `ZOKU_S3_SECRET_KEY` | Kredensial dengan akses baca dan unggah objek pada bucket itu |
| `ZOKU_S3_REGION` | Region bucket jika diwajibkan penyedia |
| `ZOKU_S3_SESSION_TOKEN` | Token sesi jika penyedia memakai kredensial sementara |

Terapkan konfigurasi pada API dan worker dengan `~/.config/zoku-install/zoku-compose up -d --force-recreate api worker`. Pilih **S3** saat mengunggah rilis baru. R2 dan layanan S3 lainnya menampilkan awalan `launcher/` dan `modpack/` sebagai folder di dashboard. Awalan ini muncul setelah unggahan pertama. Berkas lama di akar bucket atau di `packs/` masih dapat diunduh. Arsip modpack dirakit dan diperiksa di disk sebelum dikirim ke bucket. Unduhan tetap dilayani lewat API Zoku dan mendukung byte range.

Instalasi dari skema S3 lama perlu mengikuti prosedur pemulihan versi sebelumnya sebelum mengandalkan bucket yang baru. Simpan konfigurasi bucket selama rilis yang disimpan di sana masih digunakan.

## 8. Build installer Windows untuk server ini

Pada Windows, buka checkout repo yang berisi **Cargo.lock** dan **ops/installer/windows.iss**. Pasang Rust MSVC, build tools, dan Inno Setup. Pakai Launcher **0.0.4** atau lebih baru untuk modpack yang diunduh langsung dari ZokuService.

~~~powershell
$env:ZOKU_API_ORIGIN = 'https://api.zoku.example.net'
Remove-Item Env:ZOKU_OBJECT_ORIGIN, Env:ZOKU_BUCKET -ErrorAction SilentlyContinue

cargo +1.93.1-x86_64-pc-windows-msvc build --release --locked --manifest-path zoku-launcher/Cargo.toml
if ($LASTEXITCODE -ne 0) { throw 'Build launcher gagal' }

$iscc = "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
if (!(Test-Path -LiteralPath $iscc)) {
    $iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
}
& $iscc '/DVersion=0.3.0' 'ops/installer/windows.iss'
if ($LASTEXITCODE -ne 0) { throw 'Build installer gagal' }

Get-FileHash -Algorithm SHA256 'out/ZokuLauncher-windows-x86_64.exe'
~~~

Hasilnya **out/ZokuLauncher-windows-x86_64.exe**. Salin ke server melalui kanal transfer yang biasa kamu gunakan. Installer ini tidak memakai tanda tangan penerbit Windows (Authenticode), jadi Windows bisa menampilkan peringatan. [Panduan operasi installer](OPERASI.md)

Pemain bisa memilih folder pemasangan. Di halaman terakhir ada pilihan **Buat shortcut di desktop** dan **Buka ZokuLauncher sekarang**.

## 9. Unggah dan terbitkan installer

Di Panel, buka **Rilis launcher**. Pilih sistem, isi versi yang sama dengan versi di dalam launcher, lalu unggah berkasnya. Worker mencocokkan ukuran dan SHA-256. Setelah berstatus **Siap diterbitkan**, klik **Terbitkan**, tulis ringkasan dan catatan untuk pemain, lalu setujui.

CLI `zoku release` di server masih tersedia sebagai cadangan.

## 10. Tes sebagai pemain

1. Di Windows lain, buka ZokuWebsite. Tanpa login, klik **Unduh untuk Windows**. Uji juga ZIP modpack Minimal dan Regular.
2. Cocokkan SHA-256 unduhan dengan nilai yang tampil di website.
3. Jalankan installer dan buka launcher. Isi nama offline atau masuk dengan Microsoft. Untuk uji unduh instance, unggah modpack ZIP yang cocok dari tab **Modpack** terlebih dahulu. Launcher memasang Java, Minecraft, dan NeoForge sendiri; sediakan sekitar 1 GB kuota dan ruang disk sesuai [panduan alur utama](ALUR-UTAMA.md).

| Gejala | Periksa |
|---|---|
| Daftar mengembalikan 403 | Buka halaman dari hostname Website yang sama persis dengan **WEB_ORIGIN**, termasuk HTTPS. |
| Panel kembali ke login | Cocokkan **PANEL_ORIGIN**, peran, waktu server dan perangkat, serta kode autentikator yang masih baru. |
| API gagal siap | Periksa DATABASE_URL, hasil migrasi, lokasi dan izin tulis folder storage. |
| Daftar unduhan masih kosong | Pastikan worker menghasilkan **done**, kandidat **ready**, dan panel sudah menerbitkannya ke kanal stabil. |
| Domain membalas 502 | Tunnel tersambung, tetapi Zoku belum menyala atau URL di dashboard salah. Periksa dengan `zokuManage`. |
| Halaman berputar terus (terlalu banyak pengalihan) | Tunnel mengarah ke pemasangan dengan sertifikat otomatis. Pasang ulang dengan pilihan **Cloudflare Tunnel**. |
| Launcher gagal dengan HTTP 403, tetapi browser bisa | Ada tantangan Cloudflare di domain API. |
| Launcher menghubungi localhost atau menolak host unduhan | Bangun ulang installer versi minimal **0.0.4** dengan **ZOKU_API_ORIGIN** sesuai domain API. |

## Status pengujian

Diuji 24 Desember 2026 pada Alpine 3.17 di WSL 2 dengan Docker 20.10 dan sertifikat buatan sendiri: pemasangan lewat layar bertahap dengan username dan nama database sendiri, admin pertama, login Panel dengan autentikator, dua varian modpack, sinkron pemain dan ganti password, penerbitan installer, cadangan dan pemulihan database, serta mulai ulang layanan. zokuManage diuji di semua halamannya, dan akses database dicoba dari Windows dengan libpq (pustaka yang dipakai HeidiSQL). Mode Cloudflare Tunnel diuji dengan proxy tiruan yang mengurus HTTPS dan menolak kiriman di atas 100 MB, belum dengan Tunnel sungguhan.

Belum diuji: domain asli dengan sertifikat otomatis, pengiriman email Gmail, layanan menyala sendiri setelah server di-reboot (OpenRC), dan firewall.
