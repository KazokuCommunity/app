# Pekerjaan Kazoku yang belum selesai

Acuan [PLAN](PLAN.md) · [F4](F4.md) · [Operasi F5–F7](OPERASI.md)

**Status rilis ditahan.** Build Go, website, panel dan launcher debug Linux berhasil. Migrasi 004, pemulihan dump sintetis dan uji OIDC simulasi sudah lulus pada PostgreSQL 17.12 di Windows. Migrasi pada salinan data proyek, penandatanganan paket, pengiriman Discord dan deployment belum dilakukan.

**Windows:** launcher debug dan UI Nocturne Pyre terbaru telah dibangun dan diuji secara lokal. Profil kustom lulus uji lokal termasuk arsip. Ini belum mencakup Minecraft nyata, layanan staging, identitas nyata, atau penerimaan lintas DPI dan aksesibilitas.

| Tahap | Yang masih perlu disediakan atau dibuktikan |
|---|---|
| [F0](F0.md) | Daftar mod wajib beserta hak distribusi, dunia staging, reservasi nama, transport login offline dan pencegahan penerusan tantangan. Aturan retensi belum diputuskan. Pemilik memegang tanggung jawab rilis. |
| F0.3 | Aplikasi Entra ZokuApp sudah terdaftar. Pada tangkapan layar terakhir, jenis akun masih organisasi sendiri dan URI pengalihan belum diisi. Dukungan akun Microsoft pribadi, redirect loopback, akses API Minecraft dan pengujian akun Java masih perlu konfirmasi. |
| [F1](F1.md) | Host Docker untuk setup bersih, MinIO dan layanan email. Kueri masih memakai pgx langsung. Ulangi validasi migrasi 004 dengan cadangan proyek dan konfigurasi staging. |
| [F2](ZOKUACCOUNT.md) | ZokuAccount memakai PostgreSQL. Verifikasi email dan reset kata sandi sudah punya alur SMTP Gmail. Pengiriman nyata menunggu konfigurasi privat. Pemetaan akun lama dan pengujian pengguna asli di staging masih terbuka. |
| [F3](F3.md) | Instalasi tepercaya Minecraft 1.21.1, NeoForge 21.1.268 dan Java 21 x64. Belum ada instalasi otomatis game dasar. Uji GPU Windows dan Linux, login resmi, dialog kata sandi game, pembatasan sebelum login, restart dan pemutusan pemain aktif. Adapter whitelist saat ini khusus lab satu host. |
| [F4.1](F4.md) | Buktikan promosi dan rollback sampai website, launcher dan server. Panel mengubah kanal dan mencatat referensi cadangan. Operator masih memulihkan dunia secara terpisah. |
| F4.2 | Buktikan hak bulanan dan Lifetime lewat akun asli, kedaluwarsa, pencabutan, isolasi profil dan konflik JAR dalam game. Periksa kebijakan monetisasi sebelum membuka Support publik. |
| F4.3–4.4 | Sediakan webhook Discord uji dan alamat server uji. Buktikan retry, penolakan izin, sinkronisasi dan changelog setelah publikasi, koreksi dan rollback. Status TCP belum mengukur kesiapan dunia. |
| [F5.1](OPERASI.md) | Jalankan workflow di GitHub dengan runner Windows dan Linux, Inno Setup, kunci distribusi serta updater terpisah dan persetujuan signing. Belum ada paket rilis bertanda tangan atau bukti instalasi, update, unduhan gagal dan rollback per OS. Tanda tangan paket terpisah belum mencakup Authenticode. |
| F5.2 | Jalankan matriks T01–T18 pada kandidat, beban staging, migrasi dan pemulihan terisolasi. Simpan bukti hasil, durasi dan versi. |
| F6 | Siapkan host, DNS/TLS, PostgreSQL, SMTP, S3 privat, server game, adapter di luar lab dan pengelolaan rahasia. Tinjau konfigurasi staging serta siapkan konfigurasi produksi terpisah. Uji dari luar jaringan hingga bermain dan pencabutan. Mode produksi belum diaktifkan. |
| F7 | Pasang Prometheus, Grafana, Alertmanager dan tujuan alarm. Jadwalkan cadangan, arsip WAL dan salinan objek. Latih operator kedua dan buktikan waktu pemulihan. Penunjukan operator, domain dan anggaran tidak diperlukan untuk mencoba launcher lokal. |

## Urutan berikutnya

1. Putuskan dan buktikan prasyarat F0 untuk versi/modpack, lisensi distribusi, autentikasi game offline, dan aturan retensi.
2. Ulangi pemulihan dan migrasi 004 pada salinan cadangan proyek di lab terisolasi.
3. Setelah akun uji dan server staging tersedia, jalankan alur nyata F2–F5 dari login sampai bermain, pencabutan dan rollback.
4. Jalankan matriks T01–T18, signing, latihan pemulihan dan monitoring sebelum meminta tinjauan gerbang rilis.
