# Alur utama Kazoku

## ZokuPanel dan ZokuService

Masuk sebagai admin. Halaman **Ringkasan** menampilkan apa yang masih perlu disiapkan.

| Halaman | Kegunaan |
|---|---|
| Modpack | mengunggah ZIP Minimal atau Regular, dan kembali ke versi lama |
| Pemain | daftar pemain server, siapa yang sedang bermain, dan ganti password |
| Rilis launcher | mengunggah, menerbitkan, dan menarik installer |
| Server | alamat server, undangan Discord, pengumuman pemeliharaan |
| Akun admin | mengundang pengelola dan mengatur perannya |
| Catatan audit | siapa mengubah apa |

Untuk modpack, pilih **Minimal** (hanya mod yang diperlukan, untuk RAM 8 GB atau kurang) atau **Regular** (ditambah mod opsional), isi versi seperti `1.2.0`, lalu unggah satu ZIP. Keduanya harus bisa masuk server yang sama, jadi mod tambahan di Regular harus mod sisi pemain. Versi yang gagal boleh diunggah ulang.

Contoh isi arsip:

~~~text
kazoku-1.2.0.zip
  mods/
    zokuLoginSystem.jar
  config/
    contoh.toml
~~~

Letakkan folder tersebut langsung di akar ZIP. `mods/` harus punya setidaknya satu JAR. Folder `config/` opsional. Nama berkas boleh memakai spasi, tanda kurung, `+`, atau diawali titik, selama hurufnya ASCII dan namanya sah di Windows. Berkas kosong ditolak. Bila ZIP ditolak, Panel menyebut berkas penyebabnya. Gunakan ZIP standar dengan entri tersimpan atau Deflate. Batas unggahan 512 MiB dan batas isi setelah diekstrak 4 GiB. Unggah mod yang diizinkan didistribusikan dan cocok dengan Minecraft 1.21.1 serta NeoForge 21.1.268.

Terapkan migrasi terbaru lalu jalankan API dan worker. Tidak ada kunci tanda tangan yang perlu disiapkan. Worker memeriksa arsip dan menerbitkan versi yang valid sebagai modpack aktif. Jika penyiapan ZIP gagal, versi aktif sebelumnya tetap tersedia. Publikasi ZIP berubah pada sisi launcher. Siapkan modpack server yang kompatibel secara terpisah.

## ZokuWebsite

Tanpa login, buka bagian unduhan. Pemain bisa mengunduh installer ZokuLauncher untuk Windows atau Linux, atau ZIP modpack Minimal/Regular jika tidak mau memakai launcher. Installer muncul setelah rilis launcher diterbitkan, dan ZIP muncul setelah modpack diunggah dari Panel. Gunakan launcher **0.0.4 atau lebih baru**; versi 0.0.3 menolak modpack yang nama berkasnya memakai spasi, tanda kurung, `+`, atau diawali titik.

Modpack bersifat publik: siapa pun yang tahu alamatnya bisa mengunduh. Unggah hanya mod yang boleh disebarkan.

## ZokuLauncher

Launcher menyarankan modpack Minimal untuk komputer dengan RAM 8 GB atau kurang; pilihannya bisa diganti di **Pengaturan**. Pilih **Masuk Microsoft** atau isi nama offline, klik **Unduh Instance**, lalu **Main Sekarang**. ZokuAccount tidak diperlukan. Launcher mencocokkan ukuran dan SHA-256 ZIP dengan manifest sebelum mengekstrak ke folder sementara. Berkas hasil ekstrak diverifikasi sebelum instance diperbarui. Folder save pemain tetap berada di direktori yang sama.

### Log dan crash

Menu samping **Log** menampilkan 400 baris terakhir dari `game\logs\latest.log`, atau dari `game\logs\launcher-output.log` (keluaran Java yang ditangkap launcher) bila itu yang lebih baru. Token akun disamarkan.

Bila Minecraft keluar dengan galat atau menulis laporan crash, launcher menampilkan popup berisi dugaan penyebab, saran, mod yang disebut di jejak galat, dan potongan log. Penyebab yang dikenali antara lain: memori, Argumen Java, mod yang kurang atau dobel, mod tidak cocok, driver grafis, dan berkas rusak. Selain itu popup menampilkan judul laporan crash atau kode keluar. Dugaan ini berdasarkan teks galat, jadi log tetap rujukan utama.

### Mod tambahan

Tombol **Mod** membuka dua tab. **Terpasang** menampilkan mod modpack (terkunci) dan mod tambahan yang bisa dimatikan atau dihapus. **Cari di Modrinth** hanya menampilkan mod untuk Minecraft 1.21.1 NeoForge yang bisa jalan di sisi pemain. **Pasang** ikut mengunduh mod yang dibutuhkan, dan setiap berkas dicek dengan SHA-512 dari Modrinth. Modpack harus sudah terpasang (tombol **UNDUH**) supaya launcher tahu mod apa yang sudah dibawa server.

Mod tambahan tersimpan di `%LOCALAPPDATA%\Kazoku\original\tambahan` beserta daftarnya di `tambahan.json`, dan disalin ke folder game saat bermain. Kalau modpack baru membawa mod yang sama, salinan tambahannya dimatikan otomatis. Kalau game berhenti dengan galat, launcher menawarkan **Matikan semua mod tambahan**. Launcher tidak menyaring mod curang.

Login Microsoft memerlukan `MICROSOFT_CLIENT_ID`, ditanam saat membangun installer atau diisi di lingkungan lab.

Pemain tidak perlu memasang apa pun sendiri. Saat **Unduh Instance**, launcher mengambil Java 21 (bila belum ada di komputer), Minecraft 1.21.1 dan asetnya dari Mojang, lalu menjalankan installer resmi NeoForge 21.1.268. Unduhan pertama sekitar 1 GB dan disimpan di `%LOCALAPPDATA%\Kazoku\minecraft` (Linux: `~/.local/share/Kazoku/minecraft`), terpisah dari `.minecraft` milik pemain. Menjalankannya lagi memeriksa berkas dan hanya mengunduh yang hilang atau rusak. ZIP modpack berisi mod dan konfigurasi saja. Jika `ZOKU_MINECRAFT_HOME` diisi, launcher memakai instalasi itu dan tidak memasang apa pun.

Mode lokal debug masih tersedia untuk uji tanpa akun. Installer dikelola di halaman **Rilis launcher**.
