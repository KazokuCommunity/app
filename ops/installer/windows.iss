; Installer ZokuLauncher. Bangun dengan: ISCC /DVersion=x.y.z ops\installer\windows.iss
#ifndef Version
  #error Isi versi launcher, misalnya /DVersion=0.1.0
#endif

[Setup]
AppId=Kazoku.ZokuLauncher
AppName=ZokuLauncher
AppVersion={#Version}
AppPublisher=Kazoku Community
DefaultDirName={localappdata}\Programs\ZokuLauncher
; Halaman folder selalu tampil, juga saat memperbarui.
DisableDirPage=no
DisableProgramGroupPage=yes
DisableReadyPage=yes
DisableWelcomePage=yes
WizardStyle=modern
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
Compression=lzma2
SolidCompression=yes
CloseApplications=yes
SetupIconFile=..\..\zoku-launcher\assets\zoku.ico
WizardImageFile=sisi.png
WizardSmallImageFile=zoku-launcher.png
UninstallDisplayIcon={app}\zoku-launcher.exe
OutputDir=..\..\out
OutputBaseFilename=ZokuLauncher-windows-x86_64

[Files]
Source: "..\..\zoku-launcher\target\release\zoku-launcher.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\ZokuLauncher"; Filename: "{app}\zoku-launcher.exe"

[Run]
Filename: "{app}\zoku-launcher.exe"; Description: "Buka ZokuLauncher sekarang"; Flags: postinstall nowait skipifsilent
; Pembaruan dari dalam launcher berjalan tanpa halaman, lalu launcher dibuka lagi.
Filename: "{app}\zoku-launcher.exe"; Flags: nowait; Check: OpenAgain

[UninstallDelete]
; Shortcut desktop dibuat di halaman terakhir, jadi tidak tercatat otomatis.
Type: files; Name: "{userdesktop}\ZokuLauncher.lnk"

[Messages]
SetupAppTitle=Pasang ZokuLauncher
SetupWindowTitle=Pasang %1
UninstallAppTitle=Hapus ZokuLauncher
UninstallAppFullTitle=Hapus %1
ButtonBack=< &Kembali
ButtonNext=&Lanjut >
ButtonInstall=&Pasang
ButtonCancel=Batal
ButtonYes=&Ya
ButtonNo=&Tidak
ButtonFinish=&Selesai
ButtonBrowse=&Pilih...
ButtonWizardBrowse=&Pilih...
ButtonNewFolder=&Buat folder baru
BrowseDialogTitle=Pilih folder
BrowseDialogLabel=Pilih folder di bawah ini, lalu klik OK.
NewFolderName=Folder baru
ExitSetupTitle=Keluar dari pemasangan
ExitSetupMessage=ZokuLauncher belum terpasang. Keluar sekarang?
WizardSelectDir=Pilih folder pemasangan
SelectDirDesc=Di mana ZokuLauncher dipasang?
SelectDirLabel3=ZokuLauncher akan dipasang di folder ini.
SelectDirBrowseLabel=Klik Pilih untuk memakai folder atau drive lain.
DiskSpaceMBLabel=Launcher memerlukan [mb] MB. Data game (sekitar 2 GB) disimpan terpisah di folder AppData Anda.
DiskSpaceGBLabel=Launcher memerlukan [gb] GB. Data game (sekitar 2 GB) disimpan terpisah di folder AppData Anda.
DiskSpaceWarningTitle=Ruang disk kurang
DiskSpaceWarning=Pemasangan memerlukan %1 KB, tetapi drive ini hanya punya %2 KB.%n%nTetap lanjutkan?
DirExistsTitle=Folder sudah ada
DirExists=Folder ini sudah ada:%n%n%1%n%nTetap pasang di sini?
WizardPreparing=Menyiapkan pemasangan
PreparingDesc=ZokuLauncher sedang disiapkan.
ApplicationsFound=ZokuLauncher masih terbuka dan perlu ditutup supaya bisa diperbarui.
ApplicationsFound2=ZokuLauncher masih terbuka dan perlu ditutup supaya bisa diperbarui. Setelah selesai, aplikasi dibuka lagi.
CloseApplications=&Tutup otomatis
DontCloseApplications=&Jangan ditutup
WizardInstalling=Memasang
InstallingLabel=Tunggu sebentar, ZokuLauncher sedang dipasang.
FinishedHeadingLabel=ZokuLauncher sudah terpasang
FinishedLabel=Pilih yang ingin dilakukan, lalu klik Selesai.
FinishedLabelNoIcons=Pilih yang ingin dilakukan, lalu klik Selesai.
ClickFinish=
StatusClosingApplications=Menutup aplikasi...
StatusCreateDirs=Membuat folder...
StatusExtractFiles=Menyalin berkas...
StatusCreateIcons=Membuat shortcut...
StatusSavingUninstall=Menyimpan data penghapusan...
StatusRollback=Membatalkan perubahan...
ConfirmUninstall=Hapus %1 dari komputer ini?%n%nModpack, dunia, dan setelan game di folder AppData tidak ikut dihapus.
UninstallStatusLabel=Tunggu sebentar, %1 sedang dihapus.
StatusUninstalling=Menghapus %1...
UninstalledAll=%1 sudah dihapus.

[CustomMessages]
NameAndVersion=%1 %2

[Code]
var
  DesktopBox: TNewCheckBox;

function DesktopLink: String;
begin
  Result := ExpandConstant('{userdesktop}\ZokuLauncher.lnk');
end;

function OpenAgain: Boolean;
begin
  Result := WizardSilent and (ExpandConstant('{param:BUKALAGI|0}') = '1');
end;

procedure InitializeWizard;
begin
  { Pilihan shortcut ada di halaman terakhir, di atas "Buka ZokuLauncher sekarang". }
  DesktopBox := TNewCheckBox.Create(WizardForm);
  DesktopBox.Parent := WizardForm.FinishedPage;
  DesktopBox.Caption := 'Buat shortcut di desktop';
  DesktopBox.Checked := True;
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  { Tidak ada halaman konfirmasi lagi, jadi tombol ini langsung memasang. }
  if CurPageID = wpSelectDir then
    WizardForm.NextButton.Caption := SetupMessage(msgButtonInstall);
  if CurPageID = wpFinished then
  begin
    DesktopBox.Left := WizardForm.RunList.Left + ScaleX(4);
    DesktopBox.Width := WizardForm.RunList.Width;
    DesktopBox.Height := ScaleY(20);
    DesktopBox.Top := WizardForm.FinishedLabel.Top + WizardForm.FinishedLabel.Height + ScaleY(12);
    WizardForm.RunList.Top := DesktopBox.Top + DesktopBox.Height + ScaleY(4);
  end;
end;

{ Diperiksa sebelum menyalin, supaya pemain tidak mendapat galat di tengah jalan. }
function CanWrite(Dir: String): Boolean;
var
  Existing, Probe: String;
begin
  Existing := RemoveBackslashUnlessRoot(Dir);
  while (not DirExists(Existing)) and (ExtractFileDir(Existing) <> Existing) do
    Existing := ExtractFileDir(Existing);
  Probe := AddBackslash(Existing) + 'zoku-' + IntToStr(Random(1000000)) + '.tmp';
  Result := DirExists(Existing) and SaveStringToFile(Probe, '', False);
  if Result then
    DeleteFile(Probe);
end;

function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := True;
  if (CurPageID = wpSelectDir) and not CanWrite(WizardDirValue) then
  begin
    SuppressibleMsgBox('Folder ini tidak bisa ditulisi tanpa hak administrator.' + #13#10#13#10 +
      'Pilih folder lain, misalnya D:\ZokuLauncher.', mbError, MB_OK, IDOK);
    Result := False;
  end;
  if CurPageID = wpFinished then
  begin
    if DesktopBox.Checked then
      CreateShellLink(DesktopLink, 'ZokuLauncher', ExpandConstant('{app}\zoku-launcher.exe'), '',
        ExpandConstant('{app}'), '', 0, SW_SHOWNORMAL)
    else
      DeleteFile(DesktopLink);
  end;
end;
