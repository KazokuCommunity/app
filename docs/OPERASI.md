# F5–F7 — Distribusi dan pemulihan Kazoku

[Status dan daftar yang belum tersedia](BELUM-TERSEDIA.md) · [Prosedur rilis](F4.md)

Konfigurasi ini untuk staging Linux terisolasi. Produksi tetap tertutup. Semua perintah dijalankan dari akar proyek. Jangan pakai token, database atau kunci lab di staging.

## F5.1 — Distribusi

[Workflow manual](../.github/workflows/installer.yml) membangun paket Linux x86_64 dan Windows x64 dari Cargo.lock. Ubah versi Cargo.toml bersama Cargo.lock sebelum rilis. Gunakan variabel GitHub ZOKU_API_ORIGIN dan ZOKU_OBJECT_ORIGIN berupa origin HTTPS tanpa garis miring akhir, ZOKU_BUCKET, RELEASE_PUBLIC_KEY dan UPDATE_PUBLIC_KEY. Dua kunci publik Ed25519 harus berbeda dan berformat base64 mentah 32 byte sebelum enkode. Batasi environment signing untuk ref tepercaya dengan persetujuan pemilik. Simpan kunci tanda tangan paket Ed25519 dalam secret INSTALLER_KEY_PEM. Workflow menyimpan artefak GitHub Actions tanpa menerbitkan kanal.

1. Ambil installers-signed. Periksa setiap file dan tanda tangan terpisah dengan kunci publik paket dari sumber tepercaya. Contoh perintah `openssl pkeyutl -verify -pubin -inkey installer.pub.pem -rawin -in "$FILE" -sigfile "$FILE.sig"`. Hentikan jika verifikasi gagal. Tanda tangan ini terpisah dari Authenticode Windows.
2. Unggah file yang sama untuk rilis melalui CLI. Catat artifact_id dari respons unggahan. Validasi rilis. Pada mesin penandatanganan terpisah, siapkan UPDATE_PRIVATE_SEED dan UPDATE_PUBLIC_KEY yang sesuai serta RELEASE_PUBLIC_KEY. Seed berisi 32 byte acak dalam base64. Jangan menaruh seed pada API atau launcher.
3. Jalankan `ops/build/bin/sign-update TARGET ARTIFACT_UUID VERSION FILE OUTPUT_DIR` dengan target linux-x86_64 atau windows-x86_64. Gunakan direktori keluaran privat yang sudah ada. Salin hanya ARTIFACT_UUID.sig ke UPDATE_DIR API. File ini menandatangani metadata updater, berbeda dari tanda tangan paket di langkah pertama. Unggah ulang menghasilkan UUID baru dan perlu tanda tangan baru.
4. Terbitkan lewat [panel](F4.md). Feed /updates/{target}/x86_64/{version} menggunakan target linux atau windows. Respons 204 berarti tidak ada versi lebih tinggi. Feed menolak tanda tangan yang tidak cocok. Launcher memverifikasi metadata, target, versi, ukuran dan SHA-256 lalu menyimpan file baru di Unduhan. File tidak dieksekusi otomatis.
5. Tutup launcher. Linux memakai `sh install.sh` setelah ekstraksi paket terverifikasi. Jalankan `sh install.sh --rollback` untuk mengembalikan tautan di ~/.local/bin. Di Windows jalankan EXE yang telah diverifikasi. Untuk pemulihan jalankan kembali installer tepercaya versi sebelumnya. Simpan kedua versi beserta kunci publik, metadata dan bukti hash. Jangan hapus direktori profil pemain.

## F5.2 — Matriks keputusan

Gunakan [skenario asli T01–T18](https://github.com/KazokuCommunity/Devlopment/blob/dbda0890f0d303ec4aa665010bfe178c55561793/Project/planning/10-PENGUJIAN.md) dengan keputusan identitas [PLAN](PLAN.md). Untuk setiap ID simpan commit, OS, versi server dan paket, waktu UTC, pelaksana, hasil, bukti tanpa rahasia dan tindakan koreksi. Belum ada kelulusan kandidat F4–F7.

| ID | Bukti wajib sebelum rilis |
|---|---|
| T01–T03 | Website dan hash unduhan, pemulihan email, sesi, MFA dan penolakan akses |
| T04–T06 | Microsoft dan offline independen, login game dan reservasi, putus-sambung adapter, pencabutan, konflik revisi dan audit tunggal |
| T07–T09 | Instalasi bersih, perbaikan, gangguan disk/jaringan, manifest tidak sah dan data pemain utuh |
| T10–T11 | Kandidat privat, promosi, rollback dunia yang cocok, CLI di dua OS |
| T12–T14 | Support bulanan dan Lifetime, konflik mod, pencabutan, Discord gagal dan terkirim ulang |
| T15 | Installer bersih, pembaruan dari versi lama, penolakan paket rusak dan pemulihan pada masing-masing OS |
| T16–T18 | Restore terisolasi, alur pemain dari luar jaringan, gangguan API, Logto dan game beserta alarm |

Tambahkan migrasi database kosong dan salinan versi 003, penerapan ulang tanpa perubahan, perbandingan data dan pemulihan. Ukur latensi p95, tingkat galat, konsumsi disk serta antrean saat beban bertahap di staging. Tetapkan kapasitas dan batas penghentian sebelum menjalankan beban. Hentikan rilis bila bukti wajib gagal atau belum tersedia.

## F6 — Urutan staging

1. Siapkan host Linux, DNS dan TLS, PostgreSQL terpisah, Logto dengan email dan MFA, bucket privat HTTPS yang mendukung path-style serta versioning. Pisahkan hak migrator, API dan worker. Batasi port 8080 dan metrik pada loopback. Jangan membuka game ke publik.
2. Bangun website dan panel dengan Bun. Bangun Go Linux dari zoku-service dengan `CGO_ENABLED=0 go build -o ../ops/build/bin/ ./cmd/...`. [Compose](../ops/staging/compose.yaml) memakai host network dan biner lokal. Siapkan SERVICE_UID dan SERVICE_GID non-root, SIGNATURE_DIR, WEB_HOST, PANEL_HOST dan API_HOST berbeda. Gunakan jalur absolut eksternal untuk MIGRATOR_ENV, API_ENV dan WORKER_ENV. Jangan simpan rahasia di repo.
3. Migrator hanya memerlukan DATABASE_URL. API dan worker membutuhkan DATABASE_URL, S3_ENDPOINT tanpa skema, S3_ACCESS_KEY, S3_SECRET_KEY, ZOKU_BUCKET, RELEASE_PUBLIC_KEY, OIDC_ISSUER, OIDC_AUDIENCE, OIDC_CLIENT_ID, WEB_ORIGIN dan PANEL_ORIGIN. Gunakan koneksi DB terverifikasi. Susun WEB_CLIENT_ID, WEB_CLIENT_SECRET, PANEL_CLIENT_ID, PANEL_CLIENT_SECRET, LAUNCHER_CLIENT_ID, UPDATE_PUBLIC_KEY dan GAME_STATUS_ADDR untuk API. Worker dapat menerima DISCORD_WEBHOOK khusus staging. Jangan set ZOKU_LAB_TOKEN. Klien launcher masih memerlukan konfigurasi publik Logto dan Minecraft sesuai F3.
4. Cadangkan data lalu gunakan `docker compose -f ops/staging/compose.yaml --profile maintenance run --rm migrate`. Lanjutkan dengan `docker compose -f ops/staging/compose.yaml up -d api worker`. Periksa /livez dan /readyz pada loopback sebelum memulai edge. [Caddy](../ops/staging/Caddyfile) memeriksa sesi staf sebelum memberi aset panel. Akses pertama melalui /auth/login pada host panel setelah bootstrap admin F2.
5. Siapkan server dan adapter secara terpisah. Adapter lab masih lokal. Jangan lanjut ke publik sampai jalur login game dan konfirmasi pencabutan terbukti. Setelah uji privat, distribusikan kandidat ke penguji, jalankan matriks, lalu minta keputusan pemilik untuk produksi.

## F7 — Giliran operator dan latihan pemulihan

Awal giliran, periksa kesiapan API, status game, antrean, revisi whitelist, usia cadangan dan kapasitas disk. Scrape 127.0.0.1:8080/metrics sebagai job kazoku pada host API. Muat [aturan Prometheus](../ops/staging/alerts.yaml). Jika revisi tertinggal, periksa adapter, waktu mod membaca daftar, lalu audit whitelist.applied. Uji penolakan pemain sebelum membuka akses. Bila antrean tertahan, periksa worker, koneksi penyimpanan dan webhook. Jangan menyalin token, URL bertanda tangan atau data pemain ke tiket.

1. Jeda perubahan dan penerimaan pemain. Hentikan game secara tertib atau gunakan snapshot konsisten. Siapkan SNAPSHOT_ROOT absolut yang berisi world termasuk data autentikasi game, config, artifacts, signatures dan release.json berisi versi serta hash. Gunakan salinan objek yang cocok. Simpan kunci pemulihan terpisah.
2. Siapkan libpq service kazoku_backup dan logto_backup, PRIVATE_TMP di volume terenkripsi terpisah dari snapshot, serta RESTIC_REPOSITORY dan RESTIC_PASSWORD_FILE di luar checkout. Jalankan `sh ops/staging/backup.sh`. Catat ID snapshot lengkap. Jangan hapus cadangan lama sebelum retensi disepakati.
3. Di lingkungan terisolasi tanpa webhook atau akses keluar, jalankan `sh ops/staging/restore.sh ID_64_HEX /jalur/baru`. Skrip menolak direktori yang sudah ada dan hanya memulihkan berkas. Buat dua DB kosong terisolasi. Jalankan pg_restore dengan --exit-on-error dan --no-owner untuk setiap dump ke DB uji yang sesuai. Cocokkan peran, konfigurasi Logto, objek, hash dunia dan manifest dengan release.json. Invalidasi sesi lama sebelum menyalakan salinan layanan.
4. Hidupkan identitas, API, worker, adapter dan server uji berurutan. Periksa login baru, progres pemain, penolakan akun yang dicabut dan unduhan. Jika gagal pertahankan isolasi dan pilih snapshot konsisten sebelumnya. Catat waktu awal, titik data terakhir, durasi, penyimpangan dan persetujuan pemilik sebelum peralihan. Ulangi dengan operator kedua.

Target usulan sumber untuk DB adalah kehilangan data maksimal 15 menit dan pemulihan dua jam. Untuk dunia satu jam dan empat jam. Target pemulihan distribusi satu jam. Dump manual belum mencukupi untuk target tersebut. Arsip WAL, penjadwalan, alarm dan latihan tetap diperlukan.
