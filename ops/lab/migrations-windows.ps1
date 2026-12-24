#Requires -Version 5.1
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$PostgresBin,
    [ValidateRange(1024, 65535)][int]$Port = 55434
)

$ErrorActionPreference = 'Stop'
$project = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$pgBin = (Resolve-Path -LiteralPath $PostgresBin).Path
$migrator = Join-Path $project 'ops/build/bin/migrator.exe'
if (!(Test-Path -LiteralPath $migrator -PathType Leaf)) {
    throw 'Bangun migrator dengan ops/windows.ps1 service.'
}

function Invoke-CheckedNative($Program, [string[]]$Arguments) {
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$(Split-Path $Program -Leaf) gagal dengan kode $LASTEXITCODE." }
}

$labRoot = Join-Path $project ('ops/build/qa/migration-check-' + [guid]::NewGuid().ToString('N'))
$data = Join-Path $labRoot 'data'
$pwFile = Join-Path $labRoot 'password'
$pgCtl = Join-Path $pgBin 'pg_ctl.exe'
$pgArgs = @('-h', '127.0.0.1', '-p', "$Port", '-U', 'kazoku_lab', '-w')
$oldPassword = $env:PGPASSWORD
$oldDatabaseUrl = $env:DATABASE_URL
$oldIdentityUrl = $env:F2_TEST_DATABASE_URL
$oldRustProbe = $env:F3_RUST_TEST
$started = $false

function Invoke-LabQuery($Database, $Sql) {
    Invoke-CheckedNative (Join-Path $pgBin 'psql.exe') ($pgArgs + @('-X','-At','-v','ON_ERROR_STOP=1','-d',$Database,'-c',$Sql))
}

function Assert-LabQuery($Database, $Sql, $Expected) {
    $actual = Invoke-LabQuery $Database $Sql
    if ($actual -cne $Expected) { throw "Hasil $Database berbeda. Diharapkan $Expected. Didapat $actual." }
}

function Invoke-LabMigration($Directory, $Database) {
    Push-Location -LiteralPath $Directory
    try {
        $env:DATABASE_URL = "postgres://kazoku_lab:${env:PGPASSWORD}@127.0.0.1:$Port/${Database}?sslmode=disable"
        Invoke-CheckedNative $migrator @('up')
    } finally { Pop-Location }
}

New-Item -ItemType Directory -Path (Split-Path -Parent $labRoot) -Force | Out-Null
New-Item -ItemType Directory -Path $labRoot | Out-Null
try {
    $env:PGPASSWORD = [guid]::NewGuid().ToString('N') + [guid]::NewGuid().ToString('N')
    Set-Content -LiteralPath $pwFile -Value $env:PGPASSWORD -Encoding ASCII
    try {
        Invoke-CheckedNative (Join-Path $pgBin 'initdb.exe') @('-D',$data,'-U','kazoku_lab','--encoding=UTF8','--locale=C','--auth=scram-sha-256',"--pwfile=$pwFile")
    } finally { Remove-Item -LiteralPath $pwFile }
    Invoke-CheckedNative $pgCtl @('start','-D',$data,'-l',(Join-Path $labRoot 'postgres.log'),'-o',"-h 127.0.0.1 -p $Port",'-w')
    $started = $true

    foreach ($database in 'fresh','upgrade003','restored003') {
        Invoke-CheckedNative (Join-Path $pgBin 'createdb.exe') ($pgArgs + @($database))
    }
    Invoke-LabMigration (Join-Path $project 'zoku-service') 'fresh'
    Assert-LabQuery 'fresh' 'SELECT max(version_id) FROM goose_db_version WHERE is_applied' '10'
    Assert-LabQuery 'fresh' 'SELECT revision FROM operations' '1'

    $oldSchema = Join-Path $labRoot 'v003'
    $oldMigrations = Join-Path $oldSchema 'db/migrations'
    New-Item -ItemType Directory -Path $oldMigrations -Force | Out-Null
    foreach ($file in '001_foundation.sql','002_identity.sql','003_game.sql') {
        Copy-Item -LiteralPath (Join-Path $project "zoku-service/db/migrations/$file") -Destination $oldMigrations
    }
    Invoke-LabMigration $oldSchema 'upgrade003'
    Invoke-LabQuery 'upgrade003' @'
INSERT INTO releases(id, target, version, notes, state)
VALUES ('00000000-0000-0000-0000-000000000001', 'windows-x86_64', '1.0.0', 'Fixture', 'ready');
UPDATE channels SET release_id = '00000000-0000-0000-0000-000000000001' WHERE target = 'windows-x86_64';
INSERT INTO packs(id, version, payload, signature, stable)
VALUES ('00000000-0000-0000-0000-000000000002', '1.0.0', '', '', true);
'@
    $dump = Join-Path $labRoot 'v003.dump'
    Invoke-CheckedNative (Join-Path $pgBin 'pg_dump.exe') ($pgArgs + @('-Fc','-f',$dump,'upgrade003'))
    Invoke-LabMigration (Join-Path $project 'zoku-service') 'upgrade003'
    Invoke-LabMigration (Join-Path $project 'zoku-service') 'upgrade003'
    Assert-LabQuery 'upgrade003' 'SELECT count(*) FROM goose_db_version WHERE version_id=9 AND is_applied' '1'
    Assert-LabQuery 'upgrade003' 'SELECT count(*) FROM catalog WHERE stable' '2'
    Assert-LabQuery 'upgrade003' 'SELECT count(*) FROM publication_history' '2'
    Assert-LabQuery 'upgrade003' 'SELECT count(*) FROM notifications' '0'
    Invoke-LabQuery 'upgrade003' @'
INSERT INTO releases(id, target, version, notes, state)
VALUES ('00000000-0000-0000-0000-000000000003', 'windows-x86_64', '1.0.1', 'Fixture', 'ready');
INSERT INTO release_notes(release_id, summary, body)
VALUES ('00000000-0000-0000-0000-000000000003', 'Contoh', 'Catatan sintetis');
UPDATE channels SET release_id = '00000000-0000-0000-0000-000000000003' WHERE target = 'windows-x86_64';
'@
    Assert-LabQuery 'upgrade003' 'SELECT revision FROM operations' '2'
    Assert-LabQuery 'upgrade003' 'SELECT count(*) FROM notifications' '1'
    Assert-LabQuery 'upgrade003' 'SELECT version FROM public_notes' '1.0.1'

    Invoke-CheckedNative (Join-Path $pgBin 'pg_restore.exe') ($pgArgs + @('--exit-on-error','--single-transaction','-d','restored003',$dump))
    Assert-LabQuery 'restored003' 'SELECT max(version_id) FROM goose_db_version WHERE is_applied' '3'
    Assert-LabQuery 'restored003' 'SELECT count(*) FROM channels WHERE release_id IS NOT NULL' '1'
    Assert-LabQuery 'restored003' 'SELECT count(*) FROM packs WHERE stable' '1'
    Invoke-LabMigration (Join-Path $project 'zoku-service') 'restored003'
    Assert-LabQuery 'restored003' 'SELECT count(*) FROM publication_history' '2'
    Write-Host "Migrasi baru, upgrade 003, penerapan ulang dan restore sintetis lulus. Bukti di $labRoot"
    $env:F2_TEST_DATABASE_URL = "postgres://kazoku_lab:${env:PGPASSWORD}@127.0.0.1:$Port/fresh?sslmode=disable"
    $env:F3_RUST_TEST = $null
    Invoke-CheckedNative 'go.exe' @('-C',(Join-Path $project 'zoku-service'),'test','-mod=readonly','-count=1','-v','./internal/release','-run','^TestIdentity$')
} finally {
    try {
        if ($started) { Invoke-CheckedNative $pgCtl @('stop','-D',$data,'-m','fast','-w') }
    } finally {
        $env:PGPASSWORD = $oldPassword
        $env:DATABASE_URL = $oldDatabaseUrl
        $env:F2_TEST_DATABASE_URL = $oldIdentityUrl
        $env:F3_RUST_TEST = $oldRustProbe
    }
}
