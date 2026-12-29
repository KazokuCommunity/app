# Pindah pengembangan Kazoku ke Windows

Panduan ini memakai **Windows 11 x64**, PowerShell 7.3 atau lebih baru dan folder `C:\dev\app`. Bangun GPUI, Go, web dan mod secara native di Windows. WSL 2 hanya diperlukan bila memilih backend WSL untuk Docker atau menjalankan alat khusus Linux. Produksi tetap memakai Linux.

**Salinan kerja saat ini** ada di `D:\Project\Zoku\app-git` (clone Git). Folder `app` di sebelahnya adalah salinan lama tanpa Git. Lihat [status dan cara menjalankan](STATUS-WINDOWS.md). Jalur `C:\dev\app` di bawah adalah contoh untuk ekstraksi baru. Lewati ekstraksi jika sudah memiliki salinan kerja. Di Windows PowerShell 5.1 x64, ganti awalan `pwsh -File` dengan `powershell.exe -NoProfile -File` atau jalankan skrip langsung dari terminal.

Jika JAVA_HOME kosong, skrip mencari JDK 21 x64 di `%USERPROFILE%\.jdks`. Pilihan berlaku selama skrip berjalan. Jika JAVA_HOME sudah terisi, pastikan menunjuk JDK 21. Untuk Bun lokal, skrip mendeteksi `ops/build/tools/node_modules/@oven/bun-windows-x64/bin`. Jalankan perintah berikut dari akar proyek bila perlu memasangnya kembali.

~~~powershell
npm.cmd install --prefix ops/build/tools --ignore-scripts --no-audit --no-fund --no-save @oven/bun-windows-x64@1.4.5
~~~

**Jika hanya ingin mencoba launcher tanpa akun**, selesaikan bagian 1–3 lalu jalankan `pwsh -File .\ops\windows.ps1 launcher-local`. Docker, Bun, Go, Microsoft dan server Minecraft tidak diperlukan untuk membuka UI atau mencoba profil lokal.

## 1. Sebelum menghapus Linux

Salin arsip sumber dan berkas SHA-256 ke media lain. ZIP berisi direktori **app** dengan sumber, dokumentasi, dotfiles proyek, workflow, lockfile, Gradle Wrapper dan aset. ZIP ini merupakan salinan pekerjaan lokal. Riwayat Git dan data pribadi tidak disertakan. Jangan mengandalkan clone GitHub untuk memulihkan perubahan yang belum di-push.

| Lokasi lama | Yang perlu diselamatkan jika datanya masih digunakan |
|---|---|
| `ops/.env` | Simpan terenkripsi terpisah, termasuk konfigurasi Microsoft, kunci dan kredensial. Jangan unggah ke Git atau tempel ke chat. Untuk lab baru buat konfigurasi baru. |
| `ops/build/f1/data` | Data PostgreSQL lab. Buat dump logis database Kazoku dan Logto dari instans yang benar, simpan konfigurasi role, lalu coba restore di lingkungan terisolasi. Jangan jadikan direktori data Linux sebagai volume Windows. |
| `ops/build/f1/objects`, `ops/build/f3/objects` | Salin objek lab yang masih dibutuhkan beserta metadata versi, manifest dan kunci publik yang sesuai. Periksa volume Docker terpisah bila pernah memakai Compose. |
| `~/.local/share/Kazoku` | Tutup game dan launcher. Cadangkan profil, folder tambahan, pengaturan dan saves. Tujuan Windows ada di `%LOCALAPPDATA%\Kazoku`. Pulihkan ke folder kosong setelah memeriksa salinan. |
| Dunia dan instalasi game di luar repo | Cadangkan world, konfigurasi, dan data login game secara privat. Pasang ulang runtime, Minecraft serta NeoForge di Windows. |
| Repo spesifikasi dan pekerjaan lain | Simpan perubahan lokal secara terpisah. Repo [Devlopment](https://github.com/KazokuCommunity/Devlopment) tidak disertakan dalam arsip app. |

Jangan menghapus Linux sebelum salinan di media lain dapat dibaca dan data penting berhasil dipulihkan. Folder **ops/build** berisi data lab sekaligus cache. Jangan menghapusnya secara massal. Biner Linux, node_modules, target, dist, build dan .gradle dibuat ulang. Tidak perlu membawa sesi CLI atau token browser.

Di PowerShell, buka folder tempat ZIP dan checksum disimpan. Bandingkan juga dengan checksum dari mesin asal. Gunakan tujuan baru jika `C:\dev\app` sudah ada.

~~~powershell
$zip = '.\Kazoku-Windows.zip'
$expected = ((Get-Content "$zip.sha256" -Raw).Trim() -split '\s+')[0]
if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne $expected) { throw 'Salinan ZIP rusak' }
if (Test-Path C:\dev\app) { throw 'Folder tujuan sudah ada' }
New-Item -ItemType Directory -Force C:\dev | Out-Null
Expand-Archive -LiteralPath $zip -DestinationPath C:\dev
Set-Location C:\dev\app
Get-ChildItem -Force
~~~

Untuk melanjutkan dengan riwayat Git, clone [app](https://github.com/KazokuCommunity/app) ke direktori lain yang kosong, misalnya `C:\dev\app-git`. Bandingkan dengan hasil ekstraksi di editor, gabungkan perubahan lokal dan periksa `git status --short`. Hindari menimpa file remote yang lebih baru. Jangan menyalin folder .git lama ke hasil ekstraksi.

## 2. Peralatan Windows

Pasang sesuai komponen yang ingin dikerjakan. Buka terminal baru setelah instalasi agar PATH terbaca.

| Untuk | Aplikasi dan versi | Catatan |
|---|---|---|
| Dasar | [Git for Windows](https://git-scm.com/downloads/win), [PowerShell 7](https://learn.microsoft.com/powershell/scripting/install/installing-powershell-on-windows) | Sertakan Git Bash untuk skrip lab POSIX. Gunakan pwsh untuk skrip Windows. |
| Launcher | [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/) | Pilih **Desktop development with C++**, MSVC x64/x86 dan Windows 10 atau 11 SDK sesuai [panduan GPUI](https://gpui.rs/docs/platforms/windows/). Perbarui driver GPU. |
| Launcher | [Rustup x64](https://rust-lang.org/tools/install/) | Rust 1.93.1 MSVC sesuai lab. Cargo memasang GPUI 0.2.2 dari Cargo.lock. |
| Mod dan Java game | [Temurin JDK 21 x64](https://adoptium.net/temurin/releases/?version=21) | Pilih JDK, aktifkan PATH dan JAVA_HOME. Gradle Wrapper 9.2.1 sudah tersedia. |
| Website dan panel | [Bun](https://bun.com/docs/installation) **1.4.5** dan [Node.js](https://nodejs.org/en/download) 22.12+ lini 22 atau 24 LTS | Ikuti .bun-version dan bun.lock. Gunakan Bun untuk workspace, Node untuk alat Vite/Svelte. |
| Service dan CLI | [Go untuk Windows amd64](https://go.dev/dl/) | Versi 1.27.5 sesuai go.mod. Jangan menurunkan go.mod untuk memaksa build. |
| Lab lengkap | [Docker Desktop](https://docs.docker.com/desktop/setup/install/windows-install/) | Gunakan Linux containers dan backend WSL 2. Compose menyediakan PostgreSQL dan Mailpit. Tidak perlu server database native kedua. |
| Distribusi saja | [Inno Setup 6](https://jrsoftware.org/isdl.php) | Digunakan oleh [workflow installer](../.github/workflows/installer.yml). Tidak wajib untuk debug. |
| Editor opsional | [VS Code](https://code.visualstudio.com/) atau IDE pilihan | Ekstensi rust-analyzer, Go, Svelte for VS Code, Extension Pack for Java dan PowerShell. |

## 3. Siapkan launcher terlebih dahulu

Jalankan dari akar proyek. Jika JAVA_HOME belum diatur, pilih folder JDK 21 yang benar di pengaturan Environment Variables Windows. Arahkan ke direktori induk bin. Gunakan nama folder yang benar di komputer Anda.

~~~powershell
Set-Location C:\dev\app
rustup toolchain install 1.93.1-x86_64-pc-windows-msvc --profile minimal
rustc +1.93.1-x86_64-pc-windows-msvc -Vv
java -version
javac -version
pwsh -File .\ops\windows.ps1 doctor
pwsh -File .\ops\windows.ps1 launcher-local
~~~

Pastikan host Rust adalah x86_64-pc-windows-msvc dan Java adalah 21 x64. Perintah doctor hanya menampilkan inventaris. Peringatan alat komponen yang tidak digunakan boleh diabaikan. Skrip launcher-local membangun JAR zokuLoginSystem 1.0.0 lalu menjalankan Cargo debug dengan --uji-lokal. Build pertama mengunduh banyak dependensi. Jaga koneksi dan sediakan ruang disk.

Saat jendela terbuka, setujui ketentuannya, isi nama offline di **Pilih akun**, lalu tekan **MAIN**. Mode ini memasang mod dari build lokal, tanpa modpack dari server. Data simulasi berada di `%LOCALAPPDATA%\Kazoku\uji-lokal`. Lihat [F4](F4.md) untuk pergantian profil. Skrip PowerShell tidak membaca ops/.env. Jika ingin menguji Microsoft nanti, set MICROSOFT_CLIENT_ID di sesi launcher sesuai [status Entra](F0.md).

Untuk tombol **Main**, siapkan Minecraft Java 1.21.1 dan NeoForge 21.1.268 di Windows. Pastikan folder berisi assets, libraries, versions/1.21.1 dan versions/neoforge-21.1.268. Contoh untuk instalasi default berikut hanya berlaku jika kedua versi sudah terpasang di lokasi itu.

~~~powershell
$env:ZOKU_MINECRAFT_HOME = Join-Path $env:APPDATA '.minecraft'
Test-Path "$env:ZOKU_MINECRAFT_HOME\versions\neoforge-21.1.268\neoforge-21.1.268.json"
pwsh -File .\ops\windows.ps1 launcher-local
~~~

Login game ke server memerlukan endpoint HTTPS tepercaya sesuai [F3](F3.md). Aplikasi dapat dibuka tanpa server. Mode debug tidak memberikan akses layanan staf.

## 4. Perintah rutin

| PowerShell dari akar proyek | Hasil |
|---|---|
| `pwsh -File .\ops\windows.ps1 web` | Instal dependensi terkunci dan build website serta panel |
| `bun run dev` | Website di http://localhost:5173 |
| `bun run panel` | Panel di http://127.0.0.1:5174 |
| `pwsh -File .\ops\windows.ps1 service` | migrator.exe, zoku.exe dan zokuservice.exe di ops/build/bin |
| `pwsh -File .\ops\windows.ps1 mod` | JAR di zoku-service/integrations/neoforge/build/libs |
| `pwsh -File .\ops\windows.ps1 launcher` | Biner debug di zoku-launcher/target/debug |
| `pwsh -File .\ops\windows.ps1 build` | Seluruh build di atas tanpa menjalankan server atau mengubah database |

Untuk pemeriksaan setelah pemasangan, jalankan dari PowerShell dengan toolchain proyek. Pengujian integrasi yang membutuhkan layanan atau probe khusus Linux tetap terpisah.

~~~powershell
go -C zoku-service test ./...
cargo +1.93.1-x86_64-pc-windows-msvc test --locked --manifest-path .\zoku-launcher\Cargo.toml
$mod = '.\zoku-service\integrations\neoforge'
& "$mod\gradlew.bat" --project-dir $mod loginCheck
~~~

## 5. Lab backend opsional

Untuk login ZokuAccount dengan PostgreSQL, lihat [panduan ZokuAccount](ZOKUACCOUNT.md). Jika hanya ingin mencoba launcher lokal, lewati bagian ini. Untuk lab **baru** jalankan build service dahulu. Pastikan Docker Desktop aktif, `docker compose version` berhasil dan volume lama tidak digunakan. Buka **Git Bash** dari Git for Windows. Periksa bahwa `openssl version` dan `go version` berhasil.

~~~bash
cd /c/dev/app
sh ops/setup-local.sh --lab
docker compose --env-file ops/.env -f ops/compose.dev.yaml up -d
docker compose --env-file ops/.env -f ops/compose.dev.yaml ps
~~~

Setup membuat rahasia baru dan menolak menimpa ops/.env. Jika memulihkan lab, pertahankan konfigurasi yang cocok dengan data. Jangan jalankan setup baru pada volume lama. Jaga izin akses file privat. Lab lama yang sudah punya `ops/.env` perlu menambah baris `ZOKU_STORAGE_DIR=` berisi path absolut ke folder penyimpanan. Setelah database siap sesuai [F1](F1.md), jalankan di Git Bash pada lab baru.

~~~bash
sh ops/local.sh migrate
sh ops/local.sh bootstrap --lab
sh ops/local.sh serve
~~~

Jalankan `sh ops/local.sh worker` di Git Bash kedua dari akar proyek. Periksa http://127.0.0.1:8080/readyz untuk respons 204. Bootstrap lab tidak membuat sesi staf browser. [F2](F2.md) membahas konfigurasi autentikasi asli. Untuk menghentikan container tanpa menghapus volume gunakan `docker compose --env-file ops/.env -f ops/compose.dev.yaml stop`.

## 6. Jika ada kendala

- **link.exe atau cl.exe hilang** — buka Visual Studio Installer dan periksa komponen C++ x64 serta SDK. Coba Developer PowerShell for Visual Studio.
- **fxc.exe hilang saat build release** — periksa Windows SDK. GPUI 0.2.2 mendukung variabel GPUI_FXC_PATH dengan jalur lengkap fxc.exe.
- **Versi Java berbeda** — bandingkan `Get-Command java` dengan `$env:JAVA_HOME`. Jalankan `& "$env:JAVA_HOME\bin\java.exe" -version`.
- **Skrip unduhan diblokir** — periksa kode dan asal berkas. Gunakan perintah manual di bawah jika kebijakan komputer membatasi PowerShell. Jangan mengubah kebijakan seluruh komputer.
- **Error CRLF pada init-db.sh** — simpan ulang sebagai LF. Aturan .gitattributes mempertahankan LF untuk skrip shell dan CRLF untuk batch.
- **Game gagal mulai** — periksa metadata NeoForge, aset dan library Windows. Jangan memakai cache native Linux. Jika command line Java terlalu panjang, catat galat untuk perbaikan launcher.
- **Build web bermasalah** — pastikan dependensi dibuat ulang di Windows dengan `bun install --frozen-lockfile`. Jangan gunakan node_modules salinan Linux.

Alternatif manual dari PowerShell untuk launcher lokal jika skrip ps1 dibatasi.

~~~powershell
$mod = '.\zoku-service\integrations\neoforge'
& "$mod\gradlew.bat" --project-dir $mod jar
if ($LASTEXITCODE -ne 0) { throw 'Build mod gagal' }
cargo +1.93.1-x86_64-pc-windows-msvc run --locked --manifest-path .\zoku-launcher\Cargo.toml -- --uji-lokal
~~~

**Batas verifikasi saat ekspor Linux** — Empat program Go berhasil dikompilasi silang dari Linux untuk Windows amd64. PowerShell, Git Bash Windows, GPUI, Gradle, Docker dan permainan nyata masih perlu dijalankan pada mesin tujuan. Lihat [daftar pekerjaan tersisa](BELUM-TERSEDIA.md).
