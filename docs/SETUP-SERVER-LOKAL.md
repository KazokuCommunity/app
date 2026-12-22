# Setup Zoku di server lokal sampai installer Windows tersedia

Panduan ini memakai [installer server dari GitHub Releases](https://github.com/KazokuCommunity/app/releases/tag/server-v0.0.2), server Linux AMD64, dan Docker Compose v2. Paket berisi installer server, website, panel, API, worker, migrator, CLI, dan migrasi. Installer Windows dibangun terpisah setelah alamat API dan penyimpanan tetap.

Siapkan juga **curl**, **jq**, **openssl**, dan **sha256sum** di server. Jalankan perintah Compose dari akun operator yang sudah punya akses ke Docker.

## Instalasi interaktif pada satu server

Website, Panel, dan Service dapat berjalan pada satu host Linux. Arahkan domain masing-masing ke server yang sama. Caddy memilih aplikasi berdasarkan domain, sedangkan ZokuService tetap mendengarkan di loopback.

Jalankan langsung di terminal server:

~~~bash
curl -fsSL https://github.com/KazokuCommunity/app/releases/download/server-v0.0.2/install.sh | bash
~~~

Untuk menyimpan konfigurasi tanpa menyalakan layanan, gunakan:

~~~bash
curl -fsSL https://github.com/KazokuCommunity/app/releases/download/server-v0.0.2/install.sh | bash -s -- --configure-only
~~~

Paket disimpan di **~/.local/share/zoku-server/server-v0.0.2** untuk akun biasa, atau **/opt/zoku/server-v0.0.2** jika installer dijalankan sebagai root. Masuk ke direktori paket yang tercetak sebelum menjalankan perintah operator di bawah. Jika lebih suka mengunduh dan mengekstrak paket sendiri, gunakan kedua aset arsip dan checksum dari rilis yang sama:

~~~sh
sha256sum -c zoku-server-linux-amd64.tar.gz.sha256
sudo install -d -m 0755 -o "$(id -u)" -g "$(id -g)" /srv/zoku
tar -xzf zoku-server-linux-amd64.tar.gz -C /srv/zoku
cd /srv/zoku
bash install.sh
~~~

Installer menanyakan komponen yang dipasang dan nama domainnya, misalnya **example.net**, **panel.example.net**, dan **api.example.net**. Jika memilih ZokuService, siapkan PostgreSQL dan endpoint S3 HTTPS dari bagian 3. Installer meminta DSN dan kredensial S3 tanpa menampilkannya, membuat pasangan kunci rilis dan updater, menjalankan migrasi, lalu menyalakan API, worker, dan Caddy.

Website atau Panel yang dipasang tanpa ZokuService memakai backend yang sudah berjalan pada **127.0.0.1:8080** di server yang sama. Pastikan domainnya cocok dengan **WEB_ORIGIN** dan **PANEL_ORIGIN** backend tersebut. Pilih sertifikat TLS sendiri jika Caddy perlu memakai fullchain dan private key yang sudah kamu siapkan.

Konfigurasi tersimpan di **~/.config/zoku-install**. Untuk menyimpan konfigurasi dahulu, jalankan **bash install.sh --configure-only**. Setelah itu, **bash install.sh** melanjutkan dari konfigurasi yang sama. Tambahkan konfigurasi SMTP ke **api.env** di direktori tersebut jika ingin verifikasi email dan pemulihan kata sandi.

Setelah installer berhasil, lanjut ke bagian 7 untuk membuat admin dan menerbitkan installer Windows. Gunakan fungsi berikut untuk perintah **zoku_compose** pada langkah tersebut:

~~~bash
ZOKU_CFG="${ZOKU_INSTALL_CONFIG_DIR:-${XDG_CONFIG_HOME:-"$HOME/.config"}/zoku-install}"
zoku_compose() {
  local args=(--project-name zoku-install --env-file "$ZOKU_CFG/compose.env" -f ops/staging/compose.yaml)
  if [[ -f $ZOKU_CFG/tls.override.yaml ]]; then
    args+=(-f "$ZOKU_CFG/tls.override.yaml")
  fi
  docker compose "${args[@]}" "$@"
}
~~~

## 1. Tentukan alamat yang dipakai pemain

Ganti contoh berikut dengan domain milikmu. Keempat alamat harus bisa di-resolve dari server dan komputer pemain.

| Layanan | Contoh | Fungsi |
|---|---|---|
| ZokuWebsite | https://zoku.example.net | Pendaftaran, login, dan unduhan |
| ZokuPanel | https://panel.zoku.example.net | Login staf dan penerbitan |
| ZokuService | https://api.zoku.example.net | Login perangkat, instance, dan updater |
| Penyimpanan S3 | https://objects.zoku.example.net | Unduh dan unggah objek bertanda tangan |

Untuk pemain **satu LAN**, gunakan DNS lokal yang mengarah ke IP LAN server serta sertifikat TLS tepercaya untuk nama tersebut. Untuk pemain **dari internet**, gunakan DNS publik dan arahkan TCP 80/443 ke Caddy jika Caddy yang mengurus sertifikat. Jika server hanya dapat dijangkau lewat LAN, gunakan sertifikat yang diperoleh melalui DNS-01 atau terminasi TLS yang sudah ada. Untuk contoh sertifikat yang kamu sediakan sendiri, lihat bagian 6. Port 8080, PostgreSQL dan port MinIO langsung tetap di loopback. [Caddy Automatic HTTPS](https://caddyserver.com/docs/automatic-https)

## 2. Ekstrak paket dan siapkan folder konfigurasi

Salin arsip dan berkas SHA-256 ke server, lalu jalankan dari direktori berkas unduhan:

~~~sh
sha256sum -c zoku-server-linux-amd64.tar.gz.sha256
sudo install -d -m 0755 -o "$(id -u)" -g "$(id -g)" /srv/zoku
tar -xzf zoku-server-linux-amd64.tar.gz -C /srv/zoku
cd /srv/zoku

umask 077
ZOKU_CFG="$HOME/.config/zoku-server"
install -d -m 0700 "$ZOKU_CFG" "$ZOKU_CFG/signatures"
docker compose version
~~~

Perintah manual berikut memakai **/srv/zoku** sebagai direktori paket. Jika memakai Quick Setup, ganti direktori tersebut dengan lokasi yang tercetak oleh installer dan gunakan **~/.config/zoku-install** untuk **ZOKU_CFG**. Jika membuka terminal baru, atur kembali **ZOKU_CFG**.

## 3. Siapkan PostgreSQL dan penyimpanan objek

### PostgreSQL

Untuk database baru, contoh menjalankan PostgreSQL 17 di server yang sama dengan volume persisten. Jika sudah punya PostgreSQL, langsung buat database dan role khusus Zoku pada instance tersebut. Gunakan DSN dengan TLS terverifikasi untuk database di host lain. [PostgreSQL Official Image](https://hub.docker.com/_/postgres)

~~~sh
umask 077
printf 'POSTGRES_DB=zoku\nPOSTGRES_PASSWORD=%s\n' "$(openssl rand -hex 24)" > "$ZOKU_CFG/postgres.env"

docker run -d --name zoku-postgres --restart unless-stopped \
  --env-file "$ZOKU_CFG/postgres.env" \
  -p 127.0.0.1:55432:5432 \
  -v zoku-postgres-data:/var/lib/postgresql/data \
  postgres:17

docker exec zoku-postgres pg_isready -U postgres -d zoku
docker exec -it zoku-postgres psql -U postgres -d postgres
~~~

Di prompt **psql**, buat role aplikasi non-superuser dan tetapkan kata sandi baru. Jika memakai contoh DSN di bawah, kata sandi acak dalam format heksadesimal bisa langsung dimasukkan ke URL. Untuk karakter khusus, enkode sebagai komponen URL.

~~~sql
CREATE ROLE zoku LOGIN;
\password zoku
ALTER DATABASE zoku OWNER TO zoku;
REVOKE CONNECT ON DATABASE zoku FROM PUBLIC;
\q
~~~

Jika **pg_isready** belum siap, ulangi sebelum menjalankan psql. Untuk pemasangan awal di satu host, contoh memakai role database khusus itu untuk migrasi dan aplikasi. Kredensial superuser PostgreSQL tidak digunakan ZokuService.

### S3

Buat bucket privat, misalnya **kazoku-staging**, melalui penyedia S3 yang sudah kamu gunakan. Buat kredensial aplikasi dengan akses ke bucket itu saja, termasuk pemeriksaan bucket, baca objek, dan tulis objek. Pilih endpoint HTTPS yang kompatibel dengan tanda tangan SigV4, region **us-east-1**, dan URL path-style **/nama-bucket/nama-objek**. ZokuService menandatangani URL ke alamat yang persis sama dengan **S3_ENDPOINT**. Komputer pemain harus bisa menjangkau alamat itu karena unduhan berpindah dari Website ke S3.

Jika memakai **MinIO yang sudah berjalan di server lokal**, biarkan API MinIO terikat di loopback, misalnya **127.0.0.1:19000**, dan teruskan domain S3 lewat Caddy seperti berikut. Pakai nama objek yang sebenarnya. Biarkan Host dan path utuh agar tanda tangan tetap valid. Buat bucket melalui konsol admin privat atau **mc**, lalu jalankan **mc anonymous set none ALIAS/kazoku-staging** jika bucket pernah dibuat anonim. [Caddy reverse_proxy](https://caddyserver.com/docs/caddyfile/directives/reverse_proxy) · [MinIO Client](https://minio.community/community/minio-object-store/reference/minio-mc.html)

Tambahkan blok ini ke **ops/staging/Caddyfile** hanya jika endpoint objek berada di server ini:

~~~caddyfile
objects.zoku.example.net {
    reverse_proxy 127.0.0.1:19000
}
~~~

Jika memakai S3 terkelola, gunakan hostname endpoint penyedia dan lewati blok Caddy tambahan itu.

## 4. Buat dua pasangan kunci dan isi konfigurasi

Buat pasangan untuk tanda tangan rilis/modpack dan pasangan terpisah untuk metadata updater. Jalankan sekali saat setup awal. Simpan berkas privat untuk rilis berikutnya.

~~~sh
umask 077
(
  set -C
  ./ops/build/bin/zoku keygen > "$ZOKU_CFG/release-sign.env"
  ./ops/build/bin/zoku keygen | sed 's/^RELEASE_/UPDATE_/' > "$ZOKU_CFG/update-sign.env"
)
~~~

Pakai **RELEASE_PUBLIC_KEY** dan **UPDATE_PUBLIC_KEY** dari baris kunci publik masing-masing. Seed privat rilis dipakai worker dan operator upload. Seed privat updater dipakai proses penandatanganan metadata. Jangan salin seed ke GitHub, konfigurasi API, atau installer.

Buat **$ZOKU_CFG/compose.env** seperti ini. Pakai angka dari **id -u** dan **id -g** untuk akun operator non-root. Isi semua path dengan path absolut asli.

~~~dotenv
SERVICE_UID=1000
SERVICE_GID=1000
WEB_HOST=zoku.example.net
PANEL_HOST=panel.zoku.example.net
API_HOST=api.zoku.example.net
SIGNATURE_DIR=/home/operator/.config/zoku-server/signatures
MIGRATOR_ENV=/home/operator/.config/zoku-server/migrator.env
API_ENV=/home/operator/.config/zoku-server/api.env
WORKER_ENV=/home/operator/.config/zoku-server/worker.env
~~~

Buat **migrator.env** dengan baris **DATABASE_URL** yang sama dengan di bawah. Buat **api.env** dengan isi berikut dan ganti nilai contoh:

~~~dotenv
DATABASE_URL=postgres://zoku:GANTI_PASSWORD_DB@127.0.0.1:55432/zoku?sslmode=disable
WEB_ORIGIN=https://zoku.example.net
PANEL_ORIGIN=https://panel.zoku.example.net
S3_ENDPOINT=objects.zoku.example.net
S3_ACCESS_KEY=GANTI_ACCESS_KEY
S3_SECRET_KEY=GANTI_SECRET_KEY
ZOKU_BUCKET=kazoku-staging
RELEASE_PUBLIC_KEY=GANTI_RELEASE_PUBLIC_KEY
UPDATE_PUBLIC_KEY=GANTI_UPDATE_PUBLIC_KEY
~~~

**sslmode=disable** di contoh hanya untuk PostgreSQL di loopback host yang sama. **S3_ENDPOINT** tidak memakai skema atau path. Origin memakai HTTPS tanpa garis miring penutup. Compose paket mengatur **ZOKU_ENV=staging** dan memasang folder tanda tangan secara read-only. [Referensi berkas lingkungan Compose](https://docs.docker.com/compose/how-tos/environment-variables/set-environment-variables/)

Untuk **worker.env**, gunakan **DATABASE_URL**, **WEB_ORIGIN**, **PANEL_ORIGIN**, **S3_ENDPOINT**, **S3_ACCESS_KEY**, **S3_SECRET_KEY**, **ZOKU_BUCKET**, dan **RELEASE_PUBLIC_KEY** yang sama. Tambahkan **RELEASE_PRIVATE_SEED** dari **release-sign.env**.

Opsional, tambahkan **SMTP_USERNAME** dan **SMTP_APP_PASSWORD** ke **api.env** untuk verifikasi email dan reset kata sandi. Dengan SMTP kosong, pemain bisa daftar dengan username dan kata sandi. Jika SMTP aktif, pemain harus menyelesaikan verifikasi email sebelum login. Gunakan App Password baru dari akun Gmail pengirim yang kamu siapkan. [Panduan ZokuAccount](ZOKUACCOUNT.md)

## 5. Migrasi dan hidupkan layanan

Jika kamu menyediakan sertifikat sendiri, siapkan override di bagian 6 terlebih dahulu dan gunakan fungsi **zoku_compose** dari bagian tersebut.

~~~sh
cd /srv/zoku
ZOKU_CFG="$HOME/.config/zoku-server"
zoku_compose() {
  docker compose --env-file "$ZOKU_CFG/compose.env" -f ops/staging/compose.yaml "$@"
}

zoku_compose --profile maintenance run --rm migrate
zoku_compose up -d edge
zoku_compose up -d api worker
curl -fsS -o /dev/null -w 'API readiness: %{http_code}\n' http://127.0.0.1:8080/readyz
zoku_compose ps
~~~

Mulai edge sebelum API jika Caddy juga mengakhiri TLS untuk S3 lokal. Tunggu domain objek bisa diakses lewat HTTPS sebelum menyalakan API. Status **204** dari **/readyz** menandakan koneksi database siap. Jika layanan terus restart, cek **zoku_compose logs --tail=80 api worker edge**.

## 6. Jika kamu menyediakan sertifikat TLS sendiri

Lewati bagian ini jika Caddy sudah mendapatkan sertifikat tepercaya secara otomatis. Untuk DNS privat LAN, sertifikat dari CA publik bisa diperoleh lewat DNS-01 pada domain yang kamu miliki. Siapkan fullchain dan private key dengan izin terbatas. Sertifikat harus mencakup semua hostname yang akan memakai pasangan berkas tersebut.

Buat **ops/staging/tls.override.yaml**:

~~~yaml
services:
  edge:
    volumes:
      - /etc/kazoku/tls:/certs:ro
~~~

Tambahkan directive berikut pada setiap blok hostname Caddy yang memakai sertifikat itu:

~~~caddyfile
tls /certs/fullchain.pem /certs/privkey.pem
~~~

Gunakan definisi **zoku_compose** ini sepanjang panduan jika memakai override:

~~~sh
zoku_compose() {
  docker compose --env-file "$ZOKU_CFG/compose.env" \
    -f ops/staging/compose.yaml -f ops/staging/tls.override.yaml "$@"
}
~~~

## 7. Buat admin server dan tes daftar

1. Dari komputer lain, buka **https://zoku.example.net/auth/register**. Buat akun staf sendiri dengan kata sandi baru. Jika SMTP aktif, verifikasi emailnya.
2. Jalankan perintah berikut pada server. Ganti **nama-staf** dengan nama pengguna yang sudah didaftarkan.

~~~sh
zoku_compose exec api /bin-kazoku/zokuservice bootstrap nama-staf
zoku_compose exec api /bin-kazoku/zokuservice enroll-staff nama-staf
~~~

3. Simpan rahasia yang tampil di aplikasi autentikator TOTP enam digit. Buka **https://panel.zoku.example.net/auth/login** dan pastikan tab **Manajemen User** tersedia. Akun yang dibuat di lab Windows sebelumnya berada di database yang berbeda.
4. Buat akun pemain dari Website, masuk, dan pastikan akun terlihat di Manajemen User. Form menerima kata sandi minimal delapan karakter. Akun pemain tidak memiliki peran panel.

## 8. Build installer Windows untuk server ini

Pada Windows, buka checkout repo yang berisi **Cargo.lock** dan **ops/installer/windows.iss**. Pasang Rust MSVC, build tools, dan Inno Setup. Gunakan versi Cargo.toml. Pada paket ini versinya **0.0.2**.

~~~powershell
$env:ZOKU_API_ORIGIN = 'https://api.zoku.example.net'
$env:ZOKU_OBJECT_ORIGIN = 'https://objects.zoku.example.net'
$env:ZOKU_BUCKET = 'kazoku-staging'
$env:RELEASE_PUBLIC_KEY = 'GANTI_RELEASE_PUBLIC_KEY'
$env:UPDATE_PUBLIC_KEY = 'GANTI_UPDATE_PUBLIC_KEY'

cargo +1.93.1-x86_64-pc-windows-msvc build --release --locked --manifest-path zoku-launcher/Cargo.toml
if ($LASTEXITCODE -ne 0) { throw 'Build launcher gagal' }

$iscc = "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
if (!(Test-Path -LiteralPath $iscc)) {
    $iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
}
& $iscc '/DVersion=0.0.2' 'ops/installer/windows.iss'
if ($LASTEXITCODE -ne 0) { throw 'Build installer gagal' }

Get-FileHash -Algorithm SHA256 'out/ZokuLauncher-windows-x86_64.exe'
~~~

Hasilnya **out/ZokuLauncher-windows-x86_64.exe**. Salin ke server melalui kanal transfer yang biasa kamu gunakan. Tanda tangan rilis yang diverifikasi ZokuService berbeda dari tanda tangan penerbit Windows Authenticode. [Panduan operasi installer](OPERASI.md)

## 9. Unggah, validasi, lalu terbitkan installer

Di server, tetapkan lokasi installer yang sudah disalin. Cocokkan SHA-256 dengan hasil build Windows.

~~~sh
cd /srv/zoku
ZOKU_CFG="$HOME/.config/zoku-server"
INSTALLER="$HOME/ZokuLauncher-windows-x86_64.exe"
VERSION=0.0.2
sha256sum "$INSTALLER"

./ops/build/bin/zoku auth login
~~~

Buka URL yang ditampilkan CLI dan masukkan nama pengguna staf, kata sandi, kode perangkat, dan kode dari autentikator. Jika baru saja memakai kode autentikator untuk panel, tunggu kode berikutnya sebelum login CLI.

Jalankan **create** satu kali per versi. Simpan ID yang dihasilkan agar upload yang gagal bisa diulang tanpa membuat versi baru.

~~~sh
RELEASE_ID=$(./ops/build/bin/zoku release create \
  --target windows-x86_64 --version "$VERSION" --notes 'Installer Windows x64' \
  | jq -er '.id')

ARTIFACT_ID=$(
  set -a
  . "$ZOKU_CFG/release-sign.env"
  set +a
  ./ops/build/bin/zoku release upload "$RELEASE_ID" \
    --target windows-x86_64 --version "$VERSION" --file "$INSTALLER" \
    | jq -er '.artifact_id'
)

JOB_ID=$(./ops/build/bin/zoku release validate "$RELEASE_ID" | jq -er '.job_id')
./ops/build/bin/zoku job show "$JOB_ID"
~~~

Ulangi **job show** sampai **state** bernilai **done**. Worker memverifikasi tanda tangan, ukuran, dan SHA-256 objek. Untuk mengaktifkan feed updater pada versi ini, tandatangani metadatanya sebelum promosi:

~~~sh
(
  set -a
  . "$ZOKU_CFG/update-sign.env"
  . "$ZOKU_CFG/release-sign.env"
  set +a
  ./ops/build/bin/sign-update windows-x86_64 "$ARTIFACT_ID" "$VERSION" \
    "$INSTALLER" "$ZOKU_CFG/signatures"
)
~~~

Di ZokuPanel, buka **Rilis launcher & server**. Pilih kandidat Windows dengan versi yang sesuai dan status **ready**. Isi alasan audit, ringkasan, dan catatan, lalu klik **Simpan catatan**. Pilih kandidat kembali dan klik **Terbitkan**. Pada paket staging, promosi yang didokumentasikan berjalan melalui panel. Perintah CLI **release promote** pada endpoint lama ditolak dalam mode ini.

## 10. Tes sebagai pemain

1. Di Windows lain, buka ZokuWebsite, buat atau gunakan akun pemain, lalu masuk. Klik **Unduh berkas uji · Windows 64-bit** pada kanal staging.
2. Cocokkan SHA-256 unduhan dengan nilai yang tampil di website. Jika browser menyimpan objek dengan nama UUID tanpa ekstensi, simpan sebagai **ZokuLauncher-windows-x86_64.exe** agar tipe berkasnya sesuai.
3. Jalankan installer dan buka launcher. Klik **Masuk** dan pastikan tautan verifikasi menuju domain Website. Untuk uji unduh instance, unggah modpack ZIP yang cocok dari tab **Modpack** terlebih dahulu. Untuk uji sampai game, komputer pemain juga perlu Java 21 x64, Minecraft 1.21.1, dan NeoForge 21.1.268 sesuai [panduan alur utama](ALUR-UTAMA.md).

| Gejala | Periksa |
|---|---|
| Daftar mengembalikan 403 | Buka halaman dari hostname Website yang sama persis dengan **WEB_ORIGIN**, termasuk HTTPS. |
| Panel kembali ke login | Cocokkan **PANEL_ORIGIN**, peran, waktu server dan perangkat, serta kode autentikator yang masih baru. |
| API gagal siap | Periksa DATABASE_URL, hasil migrasi, koneksi HTTPS ke S3, bucket, dan izin kredensial. |
| Daftar unduhan masih kosong | Pastikan worker menghasilkan **done**, kandidat **ready**, dan panel sudah menerbitkannya ke kanal stabil. |
| Unduhan menuju host yang salah atau S3 mengembalikan 403 | Pastikan **S3_ENDPOINT**, DNS klien, sertifikat, Host, dan path proxy persis seperti alamat yang ditandatangani. |
| Launcher menghubungi localhost atau menolak host unduhan | Bangun ulang installer dengan **ZOKU_API_ORIGIN**, **ZOKU_OBJECT_ORIGIN**, dan **ZOKU_BUCKET** yang sesuai. |
