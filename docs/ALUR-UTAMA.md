# Alur utama Kazoku

## ZokuPanel dan ZokuService

Masuk sebagai staf dengan peran release atau admin. Pilih **Modpack**, isi versi seperti `1.2.0`, lalu unggah satu ZIP. Versi yang gagal boleh diunggah ulang. Undangan, peran, sesi dan Support ada di **Manajemen User** untuk admin.

Contoh isi arsip:

~~~text
kazoku-1.2.0.zip
  mods/
    kazoku-login.jar
  config/
    contoh.toml
~~~

Letakkan folder tersebut langsung di akar ZIP. `mods/` harus punya setidaknya satu JAR. Folder `config/` opsional. Gunakan ZIP standar dengan entri tersimpan atau Deflate. Batas unggahan 512 MiB dan batas isi setelah diekstrak 4 GiB. Unggah mod yang diizinkan didistribusikan dan cocok dengan Minecraft 1.21.1 serta NeoForge 21.1.268.

Terapkan migrasi 008 lalu jalankan API dan worker. Worker memerlukan `RELEASE_PRIVATE_SEED` yang cocok dengan `RELEASE_PUBLIC_KEY`. Simpan private seed hanya di konfigurasi worker untuk staging. Panel tidak memerlukan akses ke kunci. Worker memeriksa arsip dan menerbitkan versi yang valid sebagai modpack aktif. Jika penyiapan ZIP gagal, versi aktif sebelumnya tetap tersedia. Publikasi ZIP berubah pada sisi launcher. Siapkan modpack server yang kompatibel secara terpisah.

## ZokuWebsite

Masuk dengan ZokuAccount lalu buka bagian unduhan, pilih installer untuk Windows atau Linux, dan jalankan installer. Installer muncul setelah rilis launcher diterbitkan. Gunakan launcher **0.0.2 atau lebih baru** untuk ZIP. Launcher 0.0.2 juga bisa memasang modpack lama dari manifest per berkas.

## ZokuLauncher

Masuk dengan ZokuAccount, pilih Microsoft atau nama offline, klik **Unduh Instance**, lalu **Main Sekarang**. Launcher memeriksa tanda tangan manifest dan SHA-256 ZIP sebelum mengekstrak ke folder sementara. Berkas hasil ekstrak diverifikasi sebelum instance diperbarui. Folder save pemain tetap berada di direktori yang sama.

Pasang Java 21 x64, Minecraft 1.21.1, serta NeoForge 21.1.268 terlebih dahulu. Launcher mencari instalasi `.minecraft` standar. Jika lokasinya berbeda, arahkan `ZOKU_MINECRAFT_HOME` ke instalasi yang tepercaya. ZIP modpack berisi mod dan konfigurasi. File dasar Minecraft, loader, dan Java dipasang terpisah.

Mode lokal debug masih tersedia untuk uji tanpa akun. Pengelolaan installer serta server dapat dibuka dari **Rilis launcher & server** di panel.
