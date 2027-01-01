<div align="center">

<img src="docs/gambar/logo.png" width="128" alt="Logo Zoku">

# Zoku

Website, panel, launcher, dan layanan untuk server Minecraft **Kazoku Survival SMP**

[![Rilis server](https://img.shields.io/github/v/release/KazokuCommunity/get?label=server&color=ff7a00)](https://github.com/KazokuCommunity/get/releases/latest)
![Minecraft 1.21.1](https://img.shields.io/badge/Minecraft-1.21.1-2b2329)
![NeoForge 21.1.268](https://img.shields.io/badge/NeoForge-21.1.268-2b2329)
![Java 21](https://img.shields.io/badge/Java-21-2b2329)

[Website](https://zokuy.my.id) • [Pasang di server](#pasang-di-server) • [Pengembangan](#pengembangan) • [Merilis](#merilis) • [Dokumen](#dokumen)

<img src="docs/gambar/launcher.jpg" width="820" alt="Halaman utama ZokuLauncher">

</div>

## Isi proyek

| Bagian | Folder | Dibuat dengan | Kegunaan |
|---|---|---|---|
| **ZokuLauncher** | [zoku-launcher](zoku-launcher) | Rust, GPUI | Memasang Java, Minecraft, NeoForge, dan modpack, lalu menjalankan game |
| **ZokuWebsite** | [kazoku-website](kazoku-website) | TypeScript, Vite | Halaman publik untuk mengunduh launcher dan modpack |
| **ZokuPanel** | [zoku-panel](zoku-panel) | Svelte 5, Vite | Tempat admin mengelola modpack, pemain, rilis launcher, dan server |
| **ZokuService** | [zoku-service](zoku-service) | Go, PostgreSQL | API, worker, dan migrasi database |
| **zokuManage** | [zoku-service/cmd/zokumanage](zoku-service/cmd/zokumanage) | Go, Bubble Tea | Pengelola server di terminal |
| **zokuLoginSystem** | [zoku-service/integrations/neoforge](zoku-service/integrations/neoforge) | Java, NeoForge | Mod yang menjaga nama pemain dengan password |

Folder lain: [contracts](contracts) berisi OpenAPI dan skema, [ops](ops) berisi installer dan skrip, [docs](docs) berisi panduan.

## Cara kerjanya

```mermaid
flowchart TB
    admin([Admin]) --> panel[ZokuPanel]
    pemain([Pemain]) --> web[ZokuWebsite]
    pemain --> launcher[ZokuLauncher]
    launcher --> game[Server Minecraft + zokuLoginSystem]
    panel --> api[ZokuService]
    web --> api
    launcher --> api
    game --> api
    api --> simpan[(PostgreSQL dan berkas modpack)]
```

1. Admin mengunggah ZIP modpack **Minimal**, **Regular**, atau **High End** di ZokuPanel. Versi yang lolos pemeriksaan langsung aktif.
2. Pemain mengunduh ZokuLauncher dari website, tanpa perlu login.
3. Launcher memasang semua yang diperlukan. Pemain masuk dengan nama offline atau akun Microsoft, lalu main.
4. Saat pertama masuk server, pemain membuat password untuk menjaga namanya.

Format ZIP dan langkah lengkapnya ada di [alur utama](docs/ALUR-UTAMA.md).

## Pasang launcher di Linux

### Paket .deb

Untuk Ubuntu 24.04 dan Debian 13 pada x86_64, buka terminal di folder tempat paket `zokulauncher_0.4.2_amd64.deb` disimpan, lalu jalankan:

```sh
sudo apt install ./zokulauncher_0.4.2_amd64.deb
```

Buka **ZokuLauncher** dari menu aplikasi atau jalankan `zoku-launcher`. Untuk memperbarui instalasi ini, pasang paket `.deb` yang lebih baru lewat APT.

### Arsip .tar.gz

Paket ini dibangun di Ubuntu 24.04 untuk desktop Linux x86_64. Ekstrak arsip dan jalankan installer sebagai pengguna biasa. Sesuaikan nama arsip di perintah berikut jika nama unduhan memuat nomor versi.

```sh
mkdir -p zoku-launcher-linux
tar -xzf ZokuLauncher-linux-x86_64.tar.gz -C zoku-launcher-linux
sh zoku-launcher-linux/install.sh
```

Buka **ZokuLauncher** dari menu aplikasi atau jalankan `~/.local/bin/zoku-launcher`. Launcher mengelola Java, Minecraft, NeoForge, dan modpack. Bila memasang pembaruan ke direktori yang sama, installer menyimpan versi sebelumnya. Jalankan `sh zoku-launcher-linux/install.sh --rollback` untuk kembali ke versi itu.

## Pasang di server

Untuk instalasi baru di server Linux x86_64 dengan akses root, ambil installer langsung dari GitHub Releases:

```sh
curl -fsSL https://github.com/KazokuCommunity/get/releases/latest/download/install.sh | bash
```

| Keperluan | Perintah |
|---|---|
| Kelola server | `zokuManage` |
| Perbarui, data tetap | `curl -fsSL https://get.zokuy.my.id/update.sh \| bash` |
| Copot | `curl -fsSL https://get.zokuy.my.id/uninstall.sh \| bash` |

Persiapan domain, Cloudflare Tunnel, email, HeidiSQL, dan cadangan dijelaskan di [panduan server](docs/SETUP-SERVER-LOKAL.md).

## Pengembangan

Yang diperlukan: Bun, Go, Rust 1.93.1, dan JDK 21. Di Windows, periksa semuanya dengan:

```powershell
.\ops\windows.ps1 doctor
```

| Bagian | Jalankan atau bangun |
|---|---|
| Website | `bun run dev` |
| Panel | `bun run panel` |
| Launcher, tanpa server | `.\ops\windows.ps1 launcher-local` |
| Layanan Go | `.\ops\windows.ps1 service` |
| Mod NeoForge | `.\ops\windows.ps1 mod` |

Menjalankan tes:

```powershell
go -C zoku-service test ./...
cargo +1.93.1-x86_64-pc-windows-msvc test --locked --manifest-path zoku-launcher/Cargo.toml
```

Persiapan lengkapnya ada di [panduan Windows](docs/WINDOWS.md). Di Linux, ikuti [F1](docs/F1.md) untuk layanan dan [F3](docs/F3.md) untuk launcher.

## Merilis

Setiap update dicatat dulu di [CHANGELOG](CHANGELOG.md), lalu catatan yang sama dipakai di rilisnya.

**Server.** Push tag `server-vX.Y.Z`. GitHub Actions membangun dan menguji paketnya, lalu menerbitkannya ke repo publik [KazokuCommunity/get](https://github.com/KazokuCommunity/get) dengan catatan dari CHANGELOG. Tag tanpa catatan gagal terbit. Lihat [rilis installer server](docs/OPERASI.md#rilis-installer-server).

**Launcher.** Workflow [Kandidat ZokuLauncher](.github/workflows/installer.yml) membangun arsip Linux, paket `.deb`, dan installer Windows. Untuk build Windows lokal, lihat [panduan installer Windows](docs/SETUP-SERVER-LOKAL.md#8-build-installer-windows-untuk-server-ini). Di ZokuPanel, buka **Launcher**, pilih **Windows**, **Linux** untuk arsip `.tar.gz`, atau **Debian / Ubuntu (.deb)**, lalu unggah dan terbitkan paketnya. Website menawarkan setiap format yang sudah terbit. Ambil catatan dengan `sh ops/changelog.sh launcher-vX.Y.Z`. Baris pertama dipakai untuk ringkasan dan sisanya untuk isi catatan.

## Yang belum selesai

- CurseForge di launcher menunggu kunci API dipasang di server.
- Login Microsoft menunggu persetujuan API Minecraft dari Microsoft. Nama offline sudah bisa dipakai.
- Profil mod kustom dan Support dimatikan sementara.

## Dokumen

| Topik | Baca |
|---|---|
| Keputusan terbaru dan status | [RENCANA](docs/RENCANA.md) |
| Alur admin sampai pemain, format modpack | [ALUR-UTAMA](docs/ALUR-UTAMA.md) |
| Memasang dan mengelola server | [SETUP-SERVER-LOKAL](docs/SETUP-SERVER-LOKAL.md) |
| Password pemain dan mod login | [ZOKU-LOGIN-SYSTEM](docs/ZOKU-LOGIN-SYSTEM.md) |
| Akun admin, email, autentikator, dan passkey | [ZOKUACCOUNT](docs/ZOKUACCOUNT.md) |
| Rilis, staging, dan pemulihan | [OPERASI](docs/OPERASI.md) |
| Kontrak HTTP | [openapi.yaml](contracts/openapi.yaml) |

<details>
<summary><b>Catatan pengembangan lama</b></summary>

<br>

Dokumen ini ditulis selama pengerjaan. Kalau isinya berbeda, ikuti [RENCANA](docs/RENCANA.md).

[PLAN](docs/PLAN.md) • [F0](docs/F0.md) • [F1](docs/F1.md) • [F2](docs/F2.md) • [F3](docs/F3.md) • [F4](docs/F4.md) • [BELUM-TERSEDIA](docs/BELUM-TERSEDIA.md) • [STATUS-WINDOWS](docs/STATUS-WINDOWS.md) • [RINGKASAN-KAZOKU](docs/RINGKASAN-KAZOKU.md) • [Acuan visual launcher](docs/design/launcher-reference)

</details>
