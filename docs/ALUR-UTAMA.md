# Alur utama Kazoku

## ZokuPanel dan ZokuService

Masuk sebagai admin. Halaman **Ringkasan** menampilkan apa yang masih perlu disiapkan.

| Halaman | Kegunaan |
|---|---|
| Modpack | mengunggah ZIP Minimal, Regular, atau High End, dan kembali ke versi lama |
| Pemain | daftar pemain server, siapa yang sedang bermain, dan ganti password |
| Rilis launcher | mengunggah, menerbitkan, dan menarik installer |
| Server | alamat server, undangan Discord, pengumuman pemeliharaan |
| Akun admin | mengundang pengelola dan mengatur perannya |
| Catatan audit | siapa mengubah apa |

Untuk modpack, pilih **Minimal** (hanya mod yang diperlukan, untuk RAM 8 GB atau kurang), **Regular** (ditambah mod opsional), atau **High End** (tampilan paling lengkap, untuk PC kuat), isi versi seperti `1.2.0`, lalu unggah satu ZIP. Semuanya harus bisa masuk server yang sama, jadi mod tambahan di Regular dan High End harus mod sisi pemain. Versi yang gagal boleh diunggah ulang.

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

Panel masih menolak ZIP yang tidak bisa dipasang: nama yang keluar dari folder game (`../`), nama yang tidak sah di Windows (misalnya `CON` atau memakai `?`), dua berkas dengan nama sama, dan ZIP yang rusak. Pesannya menyebut berkas penyebabnya. Gunakan ZIP standar dengan entri tersimpan atau Deflate. Batasnya 512 MiB per unggahan, 4 GiB setelah diekstrak, dan 10.000 berkas.

Cara launcher memasang isinya:

| Isi | Modpack diperbarui | Pemain ganti profil |
|---|---|---|
| JAR di `mods/` | disamakan persis dengan modpack | disamakan persis dengan modpack |
| `options.txt`, `saves/` | milik pemain setelah dipasang sekali | tidak berubah |
| `servers.dat` | diganti bila Anda mengubahnya | diganti bila isinya beda |
| Lainnya, termasuk `config/`, resource pack, dan shader | diganti bila Anda mengubahnya, dihapus bila tidak ada lagi di versi baru | yang sudah ada dibiarkan, yang belum ada ditambahkan |

Berkas yang sudah diubah pemain tidak dihapus. Bila harus diganti, versi pemain dipindahkan ke folder `cadangan`. Cache dan data yang dibuat mod tidak disentuh.

Sejak launcher **0.1.2**, hanya berkas yang berbeda yang diunduh, diambil langsung dari dalam ZIP di server. ZIP-nya tidak disimpan di komputer pemain. Mod yang baru saja diganti disimpan sampai pergantian berikutnya, jadi kembali ke profil sebelumnya tidak mengunduh modpack lagi. Unggah mod yang diizinkan didistribusikan dan cocok dengan Minecraft 1.21.1 serta NeoForge 21.1.268.

Terapkan migrasi terbaru lalu jalankan API dan worker. Tidak ada kunci tanda tangan yang perlu disiapkan. Worker memeriksa arsip dan menerbitkan versi yang valid sebagai modpack aktif. Jika penyiapan ZIP gagal, versi aktif sebelumnya tetap tersedia. Publikasi ZIP berubah pada sisi launcher. Siapkan modpack server yang kompatibel secara terpisah.

## ZokuWebsite

Tanpa login, buka bagian unduhan. Pemain bisa mengunduh installer ZokuLauncher untuk Windows atau Linux, atau ZIP modpack jika tidak mau memakai launcher. Installer muncul setelah rilis launcher diterbitkan, dan ZIP muncul setelah modpack diunggah dari Panel. Modpack yang berisi lebih dari JAR di `mods/` dan `config/` biasa membutuhkan launcher **0.1.1**; launcher lama meminta pemain memperbarui.

Modpack bersifat publik: siapa pun yang tahu alamatnya bisa mengunduh. Unggah hanya mod yang boleh disebarkan.

## ZokuLauncher

Launcher menyarankan modpack Minimal untuk komputer dengan RAM 8 GB atau kurang; High End tidak pernah disarankan otomatis. Pilihannya bisa diganti di **Pengaturan**. Pilih **Masuk Microsoft** atau isi nama offline, klik **UNDUH**, lalu **MAIN**. Tombolnya **UNDUH** selama versi yang dipilih belum terpasang, dan **BERHENTI** selama Minecraft berjalan. **BERHENTI** menutup Minecraft seperti tombol X, lalu mematikannya bila belum tertutup setelah 20 detik. ZokuAccount tidak diperlukan. Setiap berkas dicocokkan ukuran dan SHA-256-nya dengan manifest sebelum dipasang. Folder save pemain tetap berada di direktori yang sama.

### Log dan crash

Menu samping **Log** menampilkan 400 baris terakhir dari `game\logs\latest.log`, atau dari `game\logs\launcher-output.log` (keluaran Java yang ditangkap launcher) bila itu yang lebih baru. Token akun disamarkan.

Bila Minecraft keluar dengan galat atau menulis laporan crash, launcher menampilkan popup berisi dugaan penyebab, saran, mod yang disebut di jejak galat, dan potongan log. Penyebab yang dikenali antara lain: memori, Argumen Java, mod yang kurang atau dobel, mod tidak cocok, driver grafis, dan berkas rusak. Selain itu popup menampilkan judul laporan crash atau kode keluar. Dugaan ini berdasarkan teks galat, jadi log tetap rujukan utama.

### Mod tambahan

Tombol **Mod** membuka dua tab. **Terpasang** menampilkan mod modpack (terkunci) dan mod tambahan yang bisa dimatikan atau dihapus. **Cari di Modrinth** hanya menampilkan mod untuk Minecraft 1.21.1 NeoForge yang bisa jalan di sisi pemain. **Pasang** ikut mengunduh mod yang dibutuhkan, dan setiap berkas dicek dengan SHA-512 dari Modrinth. Modpack harus sudah terpasang (tombol **UNDUH**) supaya launcher tahu mod apa yang sudah dibawa server.

Mod tambahan tersimpan di `%LOCALAPPDATA%\Kazoku\original\tambahan` beserta daftarnya di `tambahan.json`, dan disalin ke folder game saat bermain. Kalau modpack baru membawa mod yang sama, salinan tambahannya dimatikan otomatis. Kalau game berhenti dengan galat, launcher menawarkan **Matikan semua mod tambahan**. Launcher tidak menyaring mod curang.

Login Microsoft memerlukan `MICROSOFT_CLIENT_ID`, ditanam saat membangun installer atau diisi di lingkungan lab.

Pemain tidak perlu memasang apa pun sendiri. Saat **UNDUH** ditekan, launcher mengambil Java 21 (bila belum ada di komputer), Minecraft 1.21.1 dan asetnya dari Mojang, lalu menjalankan installer resmi NeoForge 21.1.268. Unduhan pertama sekitar 1 GB dan disimpan di `%LOCALAPPDATA%\Kazoku\minecraft` (Linux: `~/.local/share/Kazoku/minecraft`), terpisah dari `.minecraft` milik pemain. Menjalankannya lagi memeriksa berkas dan hanya mengunduh yang hilang atau rusak. Jika `ZOKU_MINECRAFT_HOME` diisi, launcher memakai instalasi itu dan tidak memasang apa pun.

Mode lokal debug masih tersedia untuk uji tanpa akun. Installer dikelola di halaman **Rilis launcher**.
