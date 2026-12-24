#Requires -Version 5.1
[CmdletBinding()]
param(
    [ValidateSet('doctor','web','service','mod','launcher','launcher-local','test-local','build')]
    [string]$Task = 'doctor'
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if ([Environment]::OSVersion.Platform -ne 'Win32NT' -or -not [Environment]::Is64BitProcess) { throw 'Gunakan PowerShell Windows x64.' }
$root = Split-Path -Parent $PSScriptRoot
$mod = Join-Path $root 'zoku-service/integrations/neoforge'
$manifest = Join-Path $root 'zoku-launcher/Cargo.toml'
$toolchain = '+1.93.1-x86_64-pc-windows-msvc'

# Gunakan alat lokal hanya selama skrip berjalan.
function Set-KazokuEnvironment {
    $bunDir = Join-Path $root 'ops/build/tools/node_modules/@oven/bun-windows-x64/bin'
    if (Test-Path -LiteralPath "$bunDir/bun.exe") { $env:Path = "$bunDir;$env:Path" }
    if ($env:JAVA_HOME) { $env:Path = "$env:JAVA_HOME\bin;$env:Path"; return }
    $jdks = Join-Path $HOME '.jdks'
    if (Test-Path -LiteralPath $jdks) {
        foreach ($jdk in (Get-ChildItem -LiteralPath $jdks -Directory | Sort-Object Name -Descending)) {
            $release = Join-Path $jdk.FullName 'release'
            if (!(Test-Path -LiteralPath $release) -or !(Test-Path -LiteralPath "$($jdk.FullName)\bin/javac.exe")) { continue }
            $info = Get-Content -LiteralPath $release
            if ($info -match '^JAVA_VERSION="21[."]' -and $info -match '^OS_ARCH="(x86_64|amd64)"') {
                $env:JAVA_HOME = $jdk.FullName
                $env:Path = "$($jdk.FullName)\bin;$env:Path"
                break
            }
        }
    }
}

function Assert-KazokuExit {
    if ($LASTEXITCODE -ne 0) { throw "Perintah gagal dengan kode $LASTEXITCODE." }
}

function Show-KazokuTools {
    foreach ($name in 'git','rustup','cargo','rustc','java','javac','go','node','bun','docker') {
        $app = Get-Command "$name.exe" -ErrorAction SilentlyContinue
        if ($app) {
            Write-Host "$name -> $($app.Source)"
            if ($name -eq "go") { go version } else { & $app.Source --version }
        } else { Write-Warning "$name tidak ada di PATH" }
    }
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio/Installer/vswhere.exe'
    if (Test-Path -LiteralPath $vswhere) {
        $msvc = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
        if ($msvc) { Write-Host "MSVC -> $msvc" } else { Write-Warning 'Komponen C++ x64 belum ditemukan.' }
    } else { Write-Warning 'Periksa instalasi Visual Studio Build Tools.' }
    if (-not $env:JAVA_HOME -or -not (Test-Path -LiteralPath "$env:JAVA_HOME/bin/javac.exe")) {
        Write-Warning 'Atur JAVA_HOME ke folder JDK 21 x64.'
    }
    if (Get-Command rustup.exe -ErrorAction SilentlyContinue) { rustup toolchain list }
    Write-Host "Bun yang dipakai proyek: $(Get-Content .bun-version)"
}

function Build-KazokuWeb {
    if ((bun --version) -ne (Get-Content .bun-version)) { throw 'Versi Bun harus sesuai .bun-version.' }
    bun install --frozen-lockfile
    Assert-KazokuExit
    bun run build
    Assert-KazokuExit
}

function Build-KazokuService {
    New-Item -ItemType Directory -Force -Path 'ops/build/bin' | Out-Null
    go -C zoku-service build -mod=readonly -o ../ops/build/bin/ ./cmd/...
    Assert-KazokuExit
}

function Build-KazokuMod {
    & "$mod/gradlew.bat" --project-dir "$mod" jar
    if ($LASTEXITCODE -ne 0) { throw 'Build Gradle gagal.' }
    if (-not (Test-Path -LiteralPath "$mod/build/libs/zokuLoginSystem-1.0.0.jar")) {
        throw 'JAR yang dipakai launcher debug tidak ditemukan.'
    }
}

function Build-KazokuLauncher {
    cargo $toolchain build --manifest-path $manifest --locked
    Assert-KazokuExit
}

$oldPath = $env:Path
$oldJava = $env:JAVA_HOME
Push-Location -LiteralPath $root
try {
    Set-KazokuEnvironment
    switch ($Task) {
        'doctor' { Show-KazokuTools }
        'web' { Build-KazokuWeb }
        'service' { Build-KazokuService }
        'mod' { Build-KazokuMod }
        'launcher' { Build-KazokuLauncher }
        'launcher-local' {
            Build-KazokuMod
            cargo $toolchain run --manifest-path $manifest --locked -- --uji-lokal
            Assert-KazokuExit
        }
        'test-local' {
            Build-KazokuMod
            cargo $toolchain test --manifest-path $manifest --locked
            Assert-KazokuExit
            cargo $toolchain test --manifest-path $manifest --locked profiles::tests::local_install_repairs_core_and_preserves_extras -- --ignored --exact
            Assert-KazokuExit
        }
        'build' {
            Build-KazokuWeb
            Build-KazokuService
            Build-KazokuMod
            Build-KazokuLauncher
        }
    }
} finally {
    $env:Path = $oldPath
    $env:JAVA_HOME = $oldJava
    Pop-Location
}
