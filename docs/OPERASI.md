# F5–F7 — Distribusi dan pemulihan Kazoku

[Status dan daftar yang belum tersedia](BELUM-TERSEDIA.md) · [Prosedur rilis](F4.md)

Konfigurasi ini untuk staging Linux terisolasi. Produksi tetap tertutup. Semua perintah dijalankan dari akar proyek. Jangan pakai token, database atau kunci lab di staging.

## F5.1 — Distribusi

[Workflow manual](../.github/workflows/installer.yml) membangun paket Linux x86_64 dan Windows x64 dari Cargo.lock. Ubah versi Cargo.toml bersama Cargo.lock sebelum rilis. Gunakan variabel GitHub ZOKU_API_ORIGIN berupa origin HTTPS tanpa garis miring akhir dan MICROSOFT_CLIENT_ID. Workflow menyimpan artefak GitHub Actions tanpa menerbitkan kanal.

1. Ambil artefak installers. Periksa dengan `sha256sum -c SHA256SUMS`.
2. Unggah file yang sama untuk rilis melalui CLI, lalu validasi rilis. Worker mencocokkan ukuran dan SHA-256 objek yang tersimpan.
3. Terbitkan lewat [panel](F4.md). Feed /updates/{target}/x86_64/{version} menggunakan target linux atau windows. Respons 204 berarti tidak ada versi lebih tinggi. Launcher memeriksa target, versi, ukuran dan SHA-256 lalu menyimpan file baru di Unduhan. File tidak dieksekusi otomatis.
4. Tutup launcher. Linux memakai `sh install.sh` setelah ekstraksi paket yang checksum-nya cocok. Jalankan `sh install.sh --rollback` untuk mengembalikan tautan di ~/.local/bin. Di Windows jalankan EXE yang checksum-nya sudah cocok. Untuk pemulihan jalankan kembali installer tepercaya versi sebelumnya. Simpan kedua versi beserta bukti hash. Jangan hapus direktori profil pemain.

## Rilis installer server

Kode ada di repo `app` (private). Hasil build diterbitkan ke repo publik [KazokuCommunity/get](https://github.com/KazokuCommunity/get/releases), yang hanya berisi paket dan skrip installer.

1. Tulis bagian `## server-vX.Y.Z — TANGGAL` di [CHANGELOG](../CHANGELOG.md), lalu commit. Isinya terbit di repo publik.
2. Push tag `server-vX.Y.Z` di repo `app`. Workflow **Installer server Zoku** membangun, menguji, lalu menerbitkannya ke repo `get` sebagai rilis terbaru, dengan catatan dari CHANGELOG. Tag tanpa catatan berhenti sebelum build.
3. `https://get.zokuy.net/install.sh`, `update.sh`, dan `uninstall.sh` langsung mengarah ke rilis itu. Untuk versi tertentu, pakai `https://github.com/KazokuCommunity/get/releases/download/server-vX.Y.Z/install.sh`.

Yang harus ada:

| Tempat | Isi |
|---|---|
| Secret Actions `RELEASE_TOKEN` di repo `app` | fine-grained token milik organisasi, hanya untuk repo `get`, izin **Contents: Read and write**. Perbarui sebelum kedaluwarsa |
| DNS Cloudflare `get` | A `192.0.2.1`, Proxied. Alamat ini hanya pengisi; permintaannya tidak pernah sampai ke sana |
| Redirect Rule Cloudflare | hostname `get.zokuy.net`, tipe Dynamic, status 302, ekspresi di bawah |

~~~text
concat("https://github.com/KazokuCommunity/get/releases/latest/download", http.request.uri.path)
~~~

## F5.2 — Matriks keputusan

Gunakan [skenario asli T01–T18](https://github.com/KazokuCommunity/Devlopment/blob/dbda0890f0d303ec4aa665010bfe178c55561793/Project/planning/10-PENGUJIAN.md) dengan keputusan identitas [PLAN](PLAN.md). Untuk setiap ID simpan commit, OS, versi server dan paket, waktu UTC, pelaksana, hasil, bukti tanpa rahasia dan tindakan koreksi. Belum ada kelulusan kandidat F4–F7.

| ID | Bukti wajib sebelum rilis |
|---|---|
| T01–T03 | Website dan hash unduhan, pemulihan email, sesi, MFA dan penolakan akses |
| T04–T06 | Microsoft dan offline independen, login game dan reservasi, putus-sambung adapter, pencabutan, konflik revisi dan audit tunggal |
| T07–T09 | Instalasi bersih, perbaikan, gangguan disk/jaringan, manifest tidak sah dan data pemain utuh |
| T10–T11 | Kandidat privat, promosi, rollback dunia yang cocok, CLI di dua OS |
| T12–T14 | Support bulanan dan Lifetime, konflik mod dan pencabutan (ditunda bersama profil kustom) |
| T15 | Installer bersih, pembaruan dari versi lama, penolakan paket rusak dan pemulihan pada masing-masing OS |
| T16–T18 | Restore terisolasi, alur pemain dari luar jaringan, gangguan API, database dan game beserta alarm |

Tambahkan migrasi database kosong dan salinan versi 003, penerapan ulang tanpa perubahan, perbandingan data dan pemulihan. Ukur latensi p95, tingkat galat, konsumsi disk serta antrean saat beban bertahap di staging. Tetapkan kapasitas dan batas penghentian sebelum menjalankan beban. Hentikan rilis bila bukti wajib gagal atau belum tersedia.

## F6 — Urutan staging

1. Siapkan host Linux, DNS dan TLS, PostgreSQL, SMTP untuk verifikasi email, dan direktori di disk server untuk penyimpanan berkas. Pisahkan hak migrator, API dan worker. Batasi port 8080 dan metrik pada loopback. Jangan membuka game ke publik.
2. Bangun website dan panel dengan Bun. Bangun Go Linux dari zoku-service dengan `CGO_ENABLED=0 go build -o ../ops/build/bin/ ./cmd/...`. [Compose](../ops/staging/compose.yaml) memakai host network dan biner lokal. Siapkan SERVICE_UID dan SERVICE_GID non-root, WEB_HOST, PANEL_HOST dan API_HOST berbeda. Gunakan jalur absolut eksternal untuk MIGRATOR_ENV, API_ENV dan WORKER_ENV. Jangan simpan rahasia di repo.
3. Migrator hanya memerlukan DATABASE_URL. API dan worker membutuhkan DATABASE_URL serta WEB_ORIGIN dan PANEL_ORIGIN berupa dua origin HTTPS yang berbeda. API dan worker juga memerlukan ZOKU_STORAGE_DIR berupa path absolut di container (`/storage`). Gunakan koneksi DB terverifikasi. API juga memerlukan SMTP_USERNAME, dan SMTP_APP_PASSWORD; tanpa SMTP pemain tidak bisa login di staging. GAME_STATUS_ADDR dan DISCORD_INVITE opsional. Jangan set ZOKU_LAB_TOKEN. Akun dan TOTP staf disiapkan sesuai [panduan ZokuAccount](ZOKUACCOUNT.md).
4. Cadangkan data lalu gunakan `docker compose -f ops/staging/compose.yaml --profile maintenance run --rm migrate`. Lanjutkan dengan `docker compose -f ops/staging/compose.yaml up -d api worker`. Periksa /livez dan /readyz pada loopback sebelum memulai edge. [Caddy](../ops/staging/Caddyfile) memeriksa sesi staf sebelum memberi aset panel. Akses pertama melalui /auth/login pada host panel setelah bootstrap admin F2.
5. Siapkan server dan adapter secara terpisah. Adapter lab masih lokal. Jangan lanjut ke publik sampai jalur login game dan konfirmasi pencabutan terbukti. Setelah uji privat, distribusikan kandidat ke penguji, jalankan matriks, lalu minta keputusan pemilik untuk produksi.

## F7 — Giliran operator dan latihan pemulihan

Untuk server yang dipasang lewat installer dengan PostgreSQL bawaan, ikuti perintah cadangan di [panduan server](SETUP-SERVER-LOKAL.md#5-cadangkan-dan-pulihkan). Langkah di bawah dipakai untuk pemasangan yang mengelola database dan snapshot sendiri.

Awal giliran, periksa kesiapan API, status game, antrean, usia cadangan dan kapasitas disk. Scrape 127.0.0.1:8080/metrics sebagai job kazoku pada host API. Muat [aturan Prometheus](../ops/staging/alerts.yaml). Bila antrean tertahan, periksa worker dan izin direktori penyimpanan. Jangan menyalin token, URL bertanda tangan atau data pemain ke tiket.

1. Jeda perubahan dan penerimaan pemain. Hentikan game secara tertib atau gunakan snapshot konsisten. Siapkan SNAPSHOT_ROOT absolut yang berisi world termasuk data autentikasi game, config, artifacts dan release.json berisi versi serta hash. Gunakan salinan objek yang cocok. Simpan kunci pemulihan terpisah.
2. Siapkan libpq service kazoku_backup, PRIVATE_TMP di volume terenkripsi terpisah dari snapshot, serta RESTIC_REPOSITORY dan RESTIC_PASSWORD_FILE di luar checkout. Jalankan `sh ops/staging/backup.sh`. Instalasi lama yang masih menyimpan database Logto menambahkan service logto_backup dan menjalankannya dengan `BACKUP_LOGTO=1`; tanpa variabel itu database Logto tidak ikut dicadangkan. Catat ID snapshot lengkap. Jangan hapus cadangan lama sebelum retensi disepakati.
3. Di lingkungan terisolasi tanpa webhook atau akses keluar, jalankan `sh ops/staging/restore.sh ID_64_HEX /jalur/baru`. Skrip menolak direktori yang sudah ada dan hanya memulihkan berkas. Buat satu DB kosong terisolasi untuk setiap dump. Jalankan pg_restore dengan --exit-on-error dan --no-owner untuk setiap dump ke DB uji yang sesuai. Cocokkan peran, akun, objek, hash dunia dan manifest dengan release.json. Invalidasi sesi lama sebelum menyalakan salinan layanan.
4. Hidupkan database, API, worker, adapter dan server uji berurutan. Periksa login baru, progres pemain, penolakan akun yang dicabut dan unduhan. Jika gagal pertahankan isolasi dan pilih snapshot konsisten sebelumnya. Catat waktu awal, titik data terakhir, durasi, penyimpangan dan persetujuan pemilik sebelum peralihan. Ulangi dengan operator kedua.

Target usulan sumber untuk DB adalah kehilangan data maksimal 15 menit dan pemulihan dua jam. Untuk dunia satu jam dan empat jam. Target pemulihan distribusi satu jam. Dump manual belum mencukupi untuk target tersebut. Arsip WAL, penjadwalan, alarm dan latihan tetap diperlukan.
