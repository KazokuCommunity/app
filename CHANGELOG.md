# Catatan perubahan

Setiap update dicatat di sini **sebelum** dirilis. Server dan launcher punya nomor versi sendiri, jadi bagiannya juga terpisah.

- Judul bagian: `## server-vX.Y.Z — TANGGAL` atau `## launcher-vX.Y.Z — TANGGAL`, yang terbaru di atas.
- Baris pertama adalah ringkasan, paling panjang 160 karakter. Di bawahnya daftar perubahan, paling panjang 3000 karakter. Batas ini mengikuti kolom catatan di ZokuPanel.
- Catatan server terbit di repo publik, jadi jangan tulis rahasia, alamat pribadi, atau celah keamanan yang belum ditutup.

## server-v0.4.9 - 2027-01-02

Panel menjaga unggahan yang sedang berjalan dan bisa menjadwalkan pembaruan server.

- Panel menahan navigasi dan logout selama unggahan serta menampilkan peringatan browser saat tab ditutup atau dimuat ulang.
- Menu Pembaruan server dapat meminta updater resmi pada host setelah penjadwal diaktifkan.
- Login Panel memuat profil admin dalam satu permintaan. Ringkasan mengurangi permintaan berkala, dan hasil ping Minecraft dipakai bersama selama 10 detik.
- Feed pembaruan launcher mendukung paket Debian dan Ubuntu.

## launcher-v0.4.4 - 2027-01-02

Launcher memeriksa versi baru setiap dibuka, dan meminta pembaruan modpack sebelum memulai Minecraft.

- Popup dan beranda menampilkan update launcher. Windows dan arsip Linux memasang pembaruan dari launcher. Paket Debian dan Ubuntu dapat diunduh dari launcher untuk dibuka dengan pengelola paket.
- Tombol utama menawarkan pembaruan modpack jika ada versi aktif yang belum terpasang.
- Halaman Terpasang memeriksa update mod tambahan dari Modrinth dan CurseForge. Pemain memilih mod yang ingin diperbarui.
- Pemeriksaan versi berjalan di latar, catatan rilis dimuat satu kali, dan tampilan kemajuan bereaksi saat pekerja mengirim perubahan.

## server-v0.4.8 - 2027-01-02

Panel menerima unggahan ZIP modpack hingga 1 GB, dan API menyediakan alamat Minecraft yang diatur di Panel.

- Unggahan modpack ke disk maupun S3 mendukung ZIP hingga 1 GiB. Paket di atas 512 MiB memerlukan ZokuLauncher 0.4.3 atau lebih baru.
- Launcher dapat membaca alamat Minecraft dari pengaturan Sambungan di Panel.

## launcher-v0.4.3 - 2027-01-02

Alamat untuk langsung masuk Minecraft mengikuti pengaturan Panel.

- Pengaturan profil menampilkan alamat dari Panel. Saat fitur langsung masuk aktif, Minecraft memakai alamat yang sama. Daftar server modpack tetap menjadi cadangan.
- Launcher dapat memasang ZIP modpack hingga 1 GiB.

## server-v0.4.7 - 2027-01-01

Panel menampilkan catatan rilis server, dan website menampilkan catatan rilis ZokuLauncher.

- Buka menu **Server → Catatan perubahan server** di Panel untuk melihat riwayat pembaruan server.
- Halaman changelog website dalam bahasa Indonesia dan Inggris menampilkan riwayat rilis ZokuLauncher.

## server-v0.4.6 - 2027-01-01

Panel dan website mendukung distribusi ZokuLauncher dalam format `.deb`.

- Panel bisa mengunggah dan menerbitkan paket launcher `.deb` untuk Debian dan Ubuntu.
- Website menawarkan unduhan `.deb` setelah paket diterbitkan di Panel. Arsip Linux `.tar.gz` tetap memakai kanal pembaruan launcher sendiri.

## server-v0.4.5 - 2027-01-01

Website menampilkan catatan perubahan dan panduan instalasi launcher Linux.

- Bagian unduhan memiliki tombol menuju halaman changelog dalam navigasi Inggris dan Indonesia.
- Panduan Linux mencakup ekstraksi arsip, menjalankan installer, dan membuka launcher dari menu aplikasi atau terminal.

## server-v0.4.4 - 2027-01-01

Unggahan S3 baru masuk ke folder launcher dan modpack yang terpisah.

- Installer masuk ke `launcher/` dan arsip modpack masuk ke `modpack/`.
- Unduhan rilis sebelumnya tetap membaca objek di akar bucket atau `packs/`.
- Perbarui instalasi yang sudah berjalan melalui [update.sh server-v0.4.4](https://github.com/KazokuCommunity/get/releases/download/server-v0.4.4/update.sh).

## server-v0.4.3 - 2027-01-01

Pengaturan S3 dari zokuManage dan pemeriksaan bucket dari Panel.

- Instalasi yang diperbarui dapat mengisi endpoint, bucket, dan kredensial dari zokuManage.
- Panel bisa menguji koneksi bucket serta menjeda unggahan S3 baru. Berkas rilis yang sudah terbit tetap bisa diunduh.
- Untuk Cloudflare R2, isi region `auto`. Isi Session Token hanya jika memakai kredensial sementara.

## server-v0.4.2 - 2027-01-01

Pilihan penyimpanan S3 dan kode QR untuk autentikator staf.

- Panel bisa memilih disk lokal atau bucket S3 privat untuk berkas rilis launcher dan modpack.
- Halaman penyiapan autentikator staf dan zokuManage menyediakan kode QR dengan pilihan memasukkan kunci secara manual.

## launcher-v0.4.2 - 2027-01-01

Paket Linux x86_64 dan pembaruan Discord Rich Presence.

- Ubuntu 24.04 dipakai untuk membangun paket Linux. Arsip berisi biner, installer, dan ikon aplikasi.
- Paket `.deb` bisa dipasang lewat APT di Ubuntu 24.04 dan Debian 13 x86_64.
- Discord Rich Presence aktif saat launcher dibuka dan diperbarui saat bermain.
- Launcher mencoba menyambung ulang jika Discord desktop dibuka belakangan.
- Status kembali ke launcher setelah Minecraft ditutup.

## launcher-v0.4.1 - 2027-01-01

Pilihan tema gelap dan terang serta transisi tab yang lebih halus.

- Tema gelap dipakai secara bawaan. Pilihan tema tersimpan di Pengaturan launcher.
- Beranda, Pustaka, Terpasang, dan Log tampil dengan transisi singkat saat berpindah tab.

## launcher-v0.4.0 - 2027-01-01

Tema terang dan Discord Rich Presence untuk ZokuLauncher.

- Discord menampilkan nama pemain dan profil modpack selama Minecraft berjalan.
- Launcher menautkan halaman catatan perubahan di website.
- Build Windows menggunakan API di `https://api.zokuy.my.id`.

## server-v0.4.1 - 2026-12-29

Website, halaman masuk, dan Panel berbahasa Inggris, dengan pilihan Bahasa Indonesia.

- Bahasa Inggris menjadi bawaan. Bahasa bisa diganti di menu website, di halaman masuk, dan di bawah menu Panel.
- Versi Indonesia website ada di `/id/`.
- Ketentuan Layanan dan Kebijakan Privasi pindah ke `/terms/` dan `/privacy/`, dalam dua bahasa.
- Email akun dan pesan pemeriksaan ZIP mengikuti bahasa yang dipilih.

## launcher-v0.3.0 — 2026-12-29

Launcher berbahasa Inggris, dengan pilihan Bahasa Indonesia.

- Bahasa Inggris menjadi bawaan, juga untuk pemain lama. Gantinya di Launcher settings.
- Ketentuan Layanan, Kebijakan Privasi, pesan galat, dan penjelasan crash tersedia dalam dua bahasa.
- Installer Windows menanyakan bahasa di awal. Pembaruan otomatis tidak menanyakannya.

## server-v0.4.0 — 2026-12-29

Panel baru, masuk dengan passkey, dan pencarian CurseForge.

- ZokuPanel ditata ulang, dengan pilihan, kalender, unggahan, dan popup baru.
- Admin bisa masuk ke Panel dengan passkey.
- Unggahan modpack wajib menyertakan catatan perubahan.
- Launcher bisa mencari di CurseForge lewat server. Kunci API-nya diisi di zokuManage.
- Website punya halaman Ketentuan Layanan dan Kebijakan Privasi.

## launcher-v0.2.0 — 2026-12-29

Tampilan baru, Pustaka mod, dan pembaruan otomatis.

- Pustaka mod, shader, dan resource pack dari Modrinth dan CurseForge. Mod, shader, dan resource pack X-ray ditolak.
- Folder mod terpisah untuk tiap profil. Setelan dan config tetap dipakai bersama.
- Login Microsoft tersimpan, dan kegagalan login dijelaskan lewat popup.
- Pembaruan dicek sekali sehari dan bisa dipasang langsung dari launcher.
- Log bisa dibagikan lewat mclo.gs.
- MAIN lebih cepat, karena berkas yang tidak berubah tidak dibaca ulang.

## server-v0.3.5 — 2026-12-25

Profil High End dan isi modpack yang lebih bebas.

- Modpack punya varian ketiga, High End, di Panel dan website.
- ZIP modpack boleh berisi berkas apa pun, termasuk `options.txt`, `servers.dat`, dan folder di dalam `mods/`. Yang ditolak hanya yang tidak bisa dipasang.

## launcher-v0.1.2 — 2026-12-25

Pembaruan modpack lebih hemat, dan setelan tetap saat ganti profil.

- Hanya berkas yang berubah yang diunduh.
- Ganti profil hanya mengganti mod. Setelan, resource pack, dan cache dibiarkan.
- Mod yang baru diganti disimpan sampai pergantian berikutnya.

## launcher-v0.1.1 — 2026-12-25

Profil High End dan tombol BERHENTI.

- Varian modpack High End bisa dipilih.
- Tombol utama mengikuti keadaan: UNDUH, MAIN, atau BERHENTI.
- Setelan pemain tidak lagi dikembalikan setiap kali MAIN ditekan.

## server-v0.3.4 — 2026-12-25

Installer server mendapat alamat unduhan singkat.

- Paket dan skrip installer terbit di repo publik KazokuCommunity/get.
- Alamat unduhan singkat mengarah ke rilis terbaru di GitHub.

## launcher-v0.1.0 — 2026-12-25

Pilihan modpack saat unduhan pertama.

- Unduhan pertama menanyakan Minimal atau Regular, lengkap dengan versi dan ukurannya.
- Tombol Saweria.
- Panel, kotak akun, dan popup tertutup bila bagian luarnya diklik.

## server-v0.3.3 — 2026-12-25

Nama berkas modpack yang sah di Windows kini diterima.

- ZIP dengan spasi, tanda kurung, tanda plus, atau awalan titik pada nama berkas tidak lagi ditolak.
- Pesan galat menyebut berkas penyebabnya.
- Modpack dengan nama berkas seperti itu memerlukan launcher 0.0.4 atau lebih baru.

## launcher-v0.0.4 — 2026-12-25

Nama berkas modpack lebih bebas, ditambah semua perubahan sejak 0.0.3.

- Menerima nama berkas modpack yang sah di Windows.
- Memasang Java, Minecraft, dan NeoForge sendiri.
- Varian modpack Minimal dan Regular, dengan saran menurut RAM.
- Mod dari Modrinth, halaman Log, dan popup crash berisi dugaan penyebab serta saran.
- Pengaturan memori dan argumen Java.
- Installer Windows bisa memilih folder dan membuat shortcut desktop.

## server-v0.3.2 — 2026-12-24

Admin dan konfigurasi server bisa diatur dari zokuManage.

- Halaman Admin: buat admin, kunci autentikator, kata sandi, dan cabut akses.
- Halaman Konfigurasi: domain, HTTPS, email, database, dan komunitas. Pengaturan lama dikembalikan bila layanan gagal menyala.
- Login database, termasuk akun HeidiSQL, bisa dilihat di zokuManage.
- Uninstall menawarkan simpan data atau hapus semua data.
- Installer mengenali pemasangan versi lain dan mencoba App Password ke Gmail sebelum dipakai.

## server-v0.3.1 — 2026-12-24

Dukungan Cloudflare Tunnel dan unggahan modpack besar.

- Langkah HTTPS menawarkan sertifikat otomatis, Cloudflare Tunnel, atau sertifikat sendiri.
- ZIP modpack dikirim per 24 MB dan dilanjutkan bila koneksi putus, sehingga batas 100 MB Cloudflare tidak lagi menghalangi.

## server-v0.3.0 — 2026-12-24

Dua varian modpack, zokuLoginSystem, dan zokuManage.

- Modpack Minimal dan Regular.
- Mod zokuLoginSystem menggantikan Kazoku Login: password dibuat di dalam game, perangkat diingat, dan nama pemain yang sedang bermain tidak bisa direbut.
- Panel tujuh halaman, website, dan halaman login bertema gelap. Rilis launcher, pemain, peran, dan audit diatur dari Panel.
- zokuManage mengelola layanan, log, port, sumber daya, dan database dari terminal.
- Installer bertahap, dengan username dan nama database pilihan sendiri.

## server-v0.2.0 — 2026-12-24

Installer server dengan PostgreSQL, dan unduhan modpack tanpa login.

- `install.sh` memasang PostgreSQL, menanyakan SMTP, dan memasang Docker di Alpine.
- Modpack dan unduhan publik tidak lagi memerlukan login.
- Status server menampilkan jumlah pemain dan tautan Discord dari Panel.
- Dihapus: anggota, whitelist, notifikasi Discord, S3, profil kustom, dan tanda tangan rilis.

## server-v0.1.0 — 2026-12-23

Panel dengan menu samping dan tabel pengelolaan akun.

## server-v0.0.9 — 2026-12-22

Akun bisa dihapus dari Panel, dan tata letak tab lebih stabil.

## server-v0.0.8 — 2026-12-22

Panel hanya bisa dibuka administrator.

## server-v0.0.7 — 2026-12-22

Login pemain diverifikasi lewat email.

## server-v0.0.6 — 2026-12-22

SMTP bisa diatur saat memperbarui server.

## server-v0.0.5 — 2026-12-22

Skrip untuk memperbarui dan mencopot server.

## server-v0.0.4 — 2026-12-22

Berkas unduhan disimpan di disk server.

## launcher-v0.0.3 — 2026-12-22

Modpack dan pembaruan launcher bisa diunduh langsung dari ZokuService.

## server-v0.0.3 — 2026-12-22

Pemeriksaan checksum installer berjalan di BusyBox.

## server-v0.0.2 — 2026-12-22

Installer server pertama yang terbit di GitHub.

## launcher-v0.0.2 — 2026-12-22

Versi awal ZokuLauncher.
