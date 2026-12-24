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

Terapkan migrasi terbaru lalu jalankan API dan worker. Tidak ada kunci tanda tangan yang perlu disiapkan. Worker memeriksa arsip dan menerbitkan versi yang valid sebagai modpack aktif. Jika penyiapan ZIP gagal, versi aktif sebelumnya tetap tersedia. Publikasi ZIP berubah pada sisi launcher. Siapkan modpack server yang kompatibel secara terpisah.

## ZokuWebsite

Tanpa login, buka bagian unduhan. Pemain bisa mengunduh installer ZokuLauncher untuk Windows atau Linux, atau **Unduh Modpack (ZIP)** jika tidak mau memakai launcher. Installer muncul setelah rilis launcher diterbitkan, dan ZIP muncul setelah modpack diunggah dari Panel. Gunakan launcher **0.0.3 atau lebih baru**.

Modpack bersifat publik: siapa pun yang tahu alamatnya bisa mengunduh. Unggah hanya mod yang boleh disebarkan.

## ZokuLauncher

Pilih **Masuk Microsoft** atau isi nama offline, klik **Unduh Instance**, lalu **Main Sekarang**. ZokuAccount tidak diperlukan. Launcher mencocokkan ukuran dan SHA-256 ZIP dengan manifest sebelum mengekstrak ke folder sementara. Berkas hasil ekstrak diverifikasi sebelum instance diperbarui. Folder save pemain tetap berada di direktori yang sama.

Login Microsoft memerlukan `MICROSOFT_CLIENT_ID`, ditanam saat membangun installer atau diisi di lingkungan lab.

Pemain tidak perlu memasang apa pun sendiri. Saat **Unduh Instance**, launcher mengambil Java 21 (bila belum ada di komputer), Minecraft 1.21.1 dan asetnya dari Mojang, lalu menjalankan installer resmi NeoForge 21.1.268. Unduhan pertama sekitar 1 GB dan disimpan di `%LOCALAPPDATA%\Kazoku\minecraft` (Linux: `~/.local/share/Kazoku/minecraft`), terpisah dari `.minecraft` milik pemain. Menjalankannya lagi memeriksa berkas dan hanya mengunduh yang hilang atau rusak. ZIP modpack berisi mod dan konfigurasi saja. Jika `ZOKU_MINECRAFT_HOME` diisi, launcher memakai instalasi itu dan tidak memasang apa pun.

Mode lokal debug masih tersedia untuk uji tanpa akun. Pengelolaan installer serta server dapat dibuka dari **Rilis launcher & server** di panel.
