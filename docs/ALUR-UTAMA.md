# Alur utama Kazoku

## Bahasa

Website, halaman masuk, ZokuPanel, ZokuLauncher, dan installer Windows tampil dalam bahasa Inggris. Bahasa Indonesia bisa dipilih di semuanya:

| Bagian | Cara mengganti |
| --- | --- |
| Website | tautan di menu atas; versi Indonesia ada di `/id/` |
| Halaman masuk dan Panel | tautan di pojok kanan atas, atau di bawah menu Panel; disimpan di cookie `zoku_lang` |
| Launcher | popup pertama, atau **Launcher settings** |
| Installer | jendela pertama; pembaruan otomatis tidak menanyakannya |

Email akun mengikuti bahasa orang yang memintanya. Catatan rilis dan pengumuman tampil persis seperti yang ditulis admin. Dokumen ini menyebut tombol dengan nama Indonesianya.

Teks baru ditulis berpasangan di tempat dipakainya: `t("English", "Indonesia")` di launcher dan Panel, `[[English||Indonesia]]` di website. Pesan halaman akun ada di `zoku-service/internal/release/lang.go`.

## ZokuPanel dan ZokuService

Masuk sebagai admin. Halaman **Ringkasan** menampilkan apa yang masih perlu disiapkan.

| Halaman | Kegunaan |
|---|---|
| Pemain | daftar pemain server, siapa yang sedang bermain, dan ganti password |
| Sambungan | alamat server, undangan Discord, pengumuman pemeliharaan |
| Pembaruan server | melihat versi paket dan menjadwalkan update Panel dan API |
| Modpack | mengunggah ZIP Minimal, Regular, atau High End beserta catatan perubahannya, dan kembali ke versi lama |
| Launcher | mengunggah, menerbitkan, dan menarik installer |
| Akun admin | mengundang pengelola dan mengatur perannya |
| Keamanan | passkey untuk masuk ke Panel tanpa kata sandi |
| Catatan audit | siapa mengubah apa |

Untuk modpack, pilih **Minimal** (hanya mod yang diperlukan, untuk RAM 8 GB atau kurang), **Regular** (ditambah mod opsional), atau **High End** (tampilan paling lengkap, untuk PC kuat), isi versi seperti `1.2.0`, tulis judul dan catatan perubahan, lalu unggah satu ZIP. Catatannya tampil di beranda dan popup pembaruan launcher. Semuanya harus bisa masuk server yang sama, jadi mod tambahan di Regular dan High End harus mod sisi pemain. Versi yang gagal boleh diunggah ulang.

### Update server dari Panel

Pasang paket server yang menyediakan `ops/installer/panel-update.sh` lewat updater terminal. Aktifkan penjadwal satu kali dari akun Linux yang sama dengan pemasang server. Skrip memakai `bash`, `curl`, dan `flock`. Gunakan direktori konfigurasi pemasangan yang sebenarnya, dengan `storage` bawaan di dalamnya.

```sh
config="${ZOKU_INSTALL_CONFIG_DIR:-${XDG_CONFIG_HOME:-$HOME/.config}/zoku-install}"
active=$(cat "$config/install-root")
install -m 700 "$active/ops/installer/panel-update.sh" "$config/panel-update.sh"
ZOKU_INSTALL_CONFIG_DIR="$config" bash "$config/panel-update.sh"
```

Masukkan baris yang dicetak oleh perintah ini ke `crontab -e` milik akun pemasang. Pastikan layanan cron berjalan.

```sh
printf '* * * * * ZOKU_INSTALL_CONFIG_DIR="%s" bash "%s/panel-update.sh" >> "%s/panel-update.log" 2>&1\n' "$config" "$config" "$config"
```

Buka **Server → Pembaruan server** sebagai admin. Setelah masuk ulang, tombol **Perbarui Panel dan API** menjadwalkan versi yang ditampilkan. Host memeriksa permintaan pada jadwal berikutnya, menjalankan updater resmi dari GitHub, dan memulai ulang layanan. Untuk menonaktifkan fitur ini, hapus baris jadwalnya dari crontab.

Contoh isi arsip:

~~~text
kazoku-1.2.0.zip
  mods/
    zokuLoginSystem.jar
  config/
    contoh.toml
  options.txt
  servers.dat
  resourcepacks/
  shaderpacks/
~~~

Isi ZIP sama seperti isi folder game. Berkas dan folder apa pun boleh ikut, termasuk folder di dalam `mods/`. Syaratnya `mods/` ada langsung di akar ZIP dan berisi setidaknya satu JAR. NeoForge hanya memuat JAR yang langsung ada di `mods/`, bukan yang ada di dalam subfoldernya.

Panel masih menolak ZIP yang tidak bisa dipasang: nama yang keluar dari folder game (`../`), nama yang tidak sah di Windows (misalnya `CON` atau memakai `?`), dua berkas dengan nama sama, dan ZIP yang rusak. Pesannya menyebut berkas penyebabnya. Gunakan ZIP standar dengan entri tersimpan atau Deflate. Batasnya 1 GiB per unggahan, 4 GiB setelah diekstrak, dan 10.000 berkas. Paket di atas 512 MiB memerlukan ZokuLauncher 0.4.3 atau lebih baru.

Cara launcher memasang isinya:

| Isi | Modpack diperbarui | Pemain ganti profil |
|---|---|---|
| JAR di `mods/` | disamakan persis dengan modpack | disamakan persis dengan modpack |
| `options.txt`, `saves/` | milik pemain setelah dipasang sekali | tidak berubah |
| `servers.dat` | diganti bila Anda mengubahnya | diganti bila isinya beda |
| Lainnya, termasuk `config/`, resource pack, dan shader | diganti bila Anda mengubahnya, dihapus bila tidak ada lagi di versi baru | yang sudah ada dibiarkan, yang belum ada ditambahkan |

Berkas yang sudah diubah pemain tidak dihapus. Bila harus diganti, versi pemain dipindahkan ke folder `cadangan`. Cache dan data yang dibuat mod tidak disentuh.

Hanya berkas yang berbeda yang diunduh, diambil langsung dari dalam ZIP di server. ZIP-nya tidak disimpan di komputer pemain.

Sejak launcher **0.2.0**, tiap profil punya folder mod sendiri. Profil yang sedang dipakai ada di `game\mods`, yang lain menunggu di `profil\<nama>\mods`. Berganti profil hanya memindahkan folder. Mod yang sama di dua profil ditautkan, jadi tidak diunduh dan tidak memakai ruang dua kali. `config/`, setelan, dan dunia tetap satu untuk semua profil. Unggah mod yang diizinkan didistribusikan dan cocok dengan Minecraft 1.21.1 serta NeoForge 21.1.268.

Terapkan migrasi terbaru lalu jalankan API dan worker. Tidak ada kunci tanda tangan yang perlu disiapkan. Worker memeriksa arsip dan menerbitkan versi yang valid sebagai modpack aktif. Jika penyiapan ZIP gagal, versi aktif sebelumnya tetap tersedia. Publikasi ZIP berubah pada sisi launcher. Siapkan modpack server yang kompatibel secara terpisah.

## ZokuWebsite

Tanpa login, buka bagian unduhan. Pemain bisa mengunduh installer ZokuLauncher untuk Windows atau Linux, atau ZIP modpack jika tidak mau memakai launcher. Installer muncul setelah rilis launcher diterbitkan, dan ZIP muncul setelah modpack diunggah dari Panel. Modpack yang berisi lebih dari JAR di `mods/` dan `config/` biasa membutuhkan launcher **0.1.1**; launcher lama meminta pemain memperbarui.

Modpack bersifat publik: siapa pun yang tahu alamatnya bisa mengunduh. Unggah hanya mod yang boleh disebarkan.

## ZokuLauncher

Saat pertama dibuka, launcher meminta persetujuan [Ketentuan Layanan](../kazoku-website/legal/terms.id.md) dan [Kebijakan Privasi](../kazoku-website/legal/privacy.id.md). Naskah yang sama tampil di website, di `/terms/` dan `/privacy/` (Inggris) serta `/id/terms/` dan `/id/privacy/`. Ubah kedua bahasa bersamaan. Kalau isinya berubah penting, naikkan `TERMS` di `zoku-launcher/src/main.rs` supaya pemain diminta menyetujui lagi.

Launcher menyarankan modpack Minimal untuk komputer dengan RAM 8 GB atau kurang; High End tidak pernah disarankan otomatis. Profil dipilih di kiri bawah. Tombol utamanya **UNDUH** selama profil yang dipilih belum terpasang, **MAIN** bila sudah, dan **BERHENTI** selama Minecraft berjalan. **BERHENTI** menutup Minecraft seperti tombol X, lalu mematikannya bila belum tertutup setelah 20 detik.

Setiap berkas dicocokkan ukuran dan SHA-256-nya dengan manifest sebelum dipasang. Saat menekan **MAIN**, berkas yang tidak berubah sejak pemeriksaan terakhir tidak dibaca ulang. **Pengaturan profil → Berkas → Verifikasi** membaca ulang semuanya.

### Pengaturan profil

Tombol di samping pemilih profil membuka popup pengaturan. Tiap profil punya memori, pengatur memori Java, argumen Java, Java pilihan sendiri, ukuran jendela, layar penuh, dan pilihan langsung masuk server. Alamat server diambil dari `servers.dat` di modpack.

### Akun

Login Microsoft disimpan di Windows Credential Manager atau keyring Linux, lalu diperbarui sendiri saat pemain menekan **MAIN**. Kalau sesinya ditolak, pemain diminta masuk lagi. Setiap penolakan dari Microsoft, Xbox, atau Mojang dijelaskan di popup. HTTP 403 dari Mojang berarti aplikasi belum disetujui, bukan akun pemain yang bermasalah.

### Pembaruan

Sekali sehari, saat pertama kali dibuka, launcher memeriksa versi launcher dan modpack. Kalau ada yang baru, muncul popup berisi catatan rilisnya. **Perbarui sekarang** mengunduh installer, mencocokkan SHA-256, memasangnya tanpa pertanyaan, lalu membuka launcher lagi. Pemain yang masih memakai 0.1.2 atau lebih lama harus memasang 0.2.0 sendiri sekali.

### Log dan crash

Halaman **Log** menampilkan 3.000 baris terakhir dari `game\logs\latest.log`, atau dari `game\logs\launcher-output.log` (keluaran Java yang ditangkap launcher) bila itu yang lebih baru. Token akun disamarkan.

**Bagikan log** mengunggah log ke [mclo.gs](https://mclo.gs) dan menyalin tautannya. Dari popup crash, yang diunggah adalah laporan crash. Token dan nama folder pengguna dihapus sebelum dikirim. Siapa pun yang punya tautannya bisa membaca log itu.

Bila Minecraft keluar dengan galat atau menulis laporan crash, launcher menampilkan popup berisi dugaan penyebab, saran, mod yang disebut di jejak galat, dan potongan log. Dugaan ini berdasarkan teks galat, jadi log tetap rujukan utama.

### Pustaka

**Pustaka** mencari mod, shader, dan resource pack di Modrinth atau CurseForge. Menekan satu hasil membuka halamannya: penjelasan, galeri, dan daftar versi. Hanya versi untuk Minecraft 1.21.1 yang ditampilkan, dan untuk mod hanya NeoForge.

- **Mod** ikut memasang mod yang dibutuhkan. Launcher membaca ID mod di dalam JAR, jadi mod yang sudah dibawa modpack tidak dipasang dua kali walaupun berasal dari situs lain. Daftar mod tambahan terpisah untuk tiap profil.
- **Shader dan resource pack** berlaku untuk semua profil dan langsung dipakai setelah dipasang. Di halaman **Terpasang**, sakelarnya mengubah `options.txt` dan `config\iris.properties`. Shader butuh mod Iris.
- **X-ray dilarang.** Apa pun yang memuat tulisan "xray", "x-ray", atau "x ray" di judul, alamat, ringkasan, nama berkas, atau ID mod tidak ditampilkan dan tidak bisa dipasang. Paket yang ditaruh sendiri di folder game dipindahkan ke `cadangan` sebelum game dibuka. Aturan ini hanya berlaku di ZokuLauncher; pemain dengan launcher lain harus dicegah dari sisi server.
- **CurseForge** butuh kunci API di server, lihat [panduan server](SETUP-SERVER-LOKAL.md#curseforge-di-launcher). Sebagian pembuat mod melarang unduhan dari luar situs CurseForge; versi itu ditandai **Hanya di situsnya**.

Kalau game berhenti dengan galat, launcher menawarkan **Matikan mod tambahan**.

Login Microsoft memerlukan `MICROSOFT_CLIENT_ID`, ditanam saat membangun installer atau diisi di lingkungan lab.

Pemain tidak perlu memasang apa pun sendiri. Saat **UNDUH** ditekan, launcher mengambil Java 21 (bila belum ada di komputer), Minecraft 1.21.1 dan asetnya dari Mojang, lalu menjalankan installer resmi NeoForge 21.1.268. Unduhan pertama sekitar 1 GB dan disimpan di `%LOCALAPPDATA%\Kazoku\minecraft` (Linux: `~/.local/share/Kazoku/minecraft`), terpisah dari `.minecraft` milik pemain. Menjalankannya lagi memeriksa berkas dan hanya mengunduh yang hilang atau rusak. Jika `ZOKU_MINECRAFT_HOME` diisi, launcher memakai instalasi itu dan tidak memasang apa pun.

Mode lokal debug masih tersedia untuk uji tanpa akun. Installer dikelola di halaman **Rilis launcher**.
