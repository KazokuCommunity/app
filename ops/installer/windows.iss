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
; Bawaannya Inggris, apa pun bahasa Windows. Pilihan pemain diingat untuk pemasangan berikutnya.
LanguageDetectionMethod=none
ShowLanguageDialog=yes

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "id"; MessagesFile: "compiler:Default.isl"

[LangOptions]
id.LanguageName=Bahasa Indonesia
id.LanguageID=$0421

[Files]
Source: "..\..\zoku-launcher\target\release\zoku-launcher.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\ZokuLauncher"; Filename: "{app}\zoku-launcher.exe"

[Run]
Filename: "{app}\zoku-launcher.exe"; Description: "{cm:OpenNow}"; Flags: postinstall nowait skipifsilent
; Pembaruan dari dalam launcher berjalan tanpa halaman, lalu launcher dibuka lagi.
Filename: "{app}\zoku-launcher.exe"; Flags: nowait; Check: OpenAgain

[UninstallDelete]
; Shortcut desktop dibuat di halaman terakhir, jadi tidak tercatat otomatis.
Type: files; Name: "{userdesktop}\ZokuLauncher.lnk"

[Messages]
en.SetupAppTitle=Install ZokuLauncher
en.SetupWindowTitle=Install %1
en.ExitSetupMessage=ZokuLauncher isn't installed yet. Exit now?
en.WizardSelectDir=Choose the install folder
en.SelectDirDesc=Where should ZokuLauncher be installed?
en.SelectDirLabel3=ZokuLauncher will be installed in this folder.
en.SelectDirBrowseLabel=Click Browse to use another folder or drive.
en.DiskSpaceMBLabel=The launcher needs [mb] MB. Game data (about 2 GB) is stored separately in your AppData folder.
en.DiskSpaceGBLabel=The launcher needs [gb] GB. Game data (about 2 GB) is stored separately in your AppData folder.
en.WizardPreparing=Preparing to install
en.PreparingDesc=ZokuLauncher is being prepared.
en.ApplicationsFound=ZokuLauncher is still open and has to close before it can be updated.
en.ApplicationsFound2=ZokuLauncher is still open and has to close before it can be updated. It reopens when the update is done.
en.WizardInstalling=Installing
en.InstallingLabel=Please wait while ZokuLauncher is installed.
en.FinishedHeadingLabel=ZokuLauncher is installed
en.FinishedLabel=Choose what to do next, then click Finish.
en.FinishedLabelNoIcons=Choose what to do next, then click Finish.
en.ClickFinish=
en.ConfirmUninstall=Remove %1 from this computer?%n%nThe modpack, worlds, and game settings in your AppData folder are not removed.

id.SetupAppTitle=Pasang ZokuLauncher
id.SetupWindowTitle=Pasang %1
id.UninstallAppTitle=Hapus ZokuLauncher
id.UninstallAppFullTitle=Hapus %1
id.ButtonBack=< &Kembali
id.ButtonNext=&Lanjut >
id.ButtonInstall=&Pasang
id.ButtonCancel=Batal
id.ButtonYes=&Ya
id.ButtonNo=&Tidak
id.ButtonFinish=&Selesai
id.ButtonBrowse=&Pilih...
id.ButtonWizardBrowse=&Pilih...
id.ButtonNewFolder=&Buat folder baru
id.BrowseDialogTitle=Pilih folder
id.BrowseDialogLabel=Pilih folder di bawah ini, lalu klik OK.
id.NewFolderName=Folder baru
id.ExitSetupTitle=Keluar dari pemasangan
id.ExitSetupMessage=ZokuLauncher belum terpasang. Keluar sekarang?
id.WizardSelectDir=Pilih folder pemasangan
id.SelectDirDesc=Di mana ZokuLauncher dipasang?
id.SelectDirLabel3=ZokuLauncher akan dipasang di folder ini.
id.SelectDirBrowseLabel=Klik Pilih untuk memakai folder atau drive lain.
id.DiskSpaceMBLabel=Launcher memerlukan [mb] MB. Data game (sekitar 2 GB) disimpan terpisah di folder AppData Anda.
id.DiskSpaceGBLabel=Launcher memerlukan [gb] GB. Data game (sekitar 2 GB) disimpan terpisah di folder AppData Anda.
id.DiskSpaceWarningTitle=Ruang disk kurang
id.DiskSpaceWarning=Pemasangan memerlukan %1 KB, tetapi drive ini hanya punya %2 KB.%n%nTetap lanjutkan?
id.DirExistsTitle=Folder sudah ada
id.DirExists=Folder ini sudah ada:%n%n%1%n%nTetap pasang di sini?
id.WizardPreparing=Menyiapkan pemasangan
id.PreparingDesc=ZokuLauncher sedang disiapkan.
id.ApplicationsFound=ZokuLauncher masih terbuka dan perlu ditutup supaya bisa diperbarui.
id.ApplicationsFound2=ZokuLauncher masih terbuka dan perlu ditutup supaya bisa diperbarui. Setelah selesai, aplikasi dibuka lagi.
id.CloseApplications=&Tutup otomatis
id.DontCloseApplications=&Jangan ditutup
id.WizardInstalling=Memasang
id.InstallingLabel=Tunggu sebentar, ZokuLauncher sedang dipasang.
id.FinishedHeadingLabel=ZokuLauncher sudah terpasang
id.FinishedLabel=Pilih yang ingin dilakukan, lalu klik Selesai.
id.FinishedLabelNoIcons=Pilih yang ingin dilakukan, lalu klik Selesai.
id.ClickFinish=
id.StatusClosingApplications=Menutup aplikasi...
id.StatusCreateDirs=Membuat folder...
id.StatusExtractFiles=Menyalin berkas...
id.StatusCreateIcons=Membuat shortcut...
id.StatusSavingUninstall=Menyimpan data penghapusan...
id.StatusRollback=Membatalkan perubahan...
id.ConfirmUninstall=Hapus %1 dari komputer ini?%n%nModpack, dunia, dan setelan game di folder AppData tidak ikut dihapus.
id.UninstallStatusLabel=Tunggu sebentar, %1 sedang dihapus.
id.StatusUninstalling=Menghapus %1...
id.UninstalledAll=%1 sudah dihapus.

[CustomMessages]
NameAndVersion=%1 %2
en.OpenNow=Open ZokuLauncher now
id.OpenNow=Buka ZokuLauncher sekarang
en.DesktopShortcut=Create a desktop shortcut
id.DesktopShortcut=Buat shortcut di desktop
en.CannotWrite=This folder can't be written to without administrator rights.%n%nChoose another folder, for example D:\ZokuLauncher.
id.CannotWrite=Folder ini tidak bisa ditulisi tanpa hak administrator.%n%nPilih folder lain, misalnya D:\ZokuLauncher.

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
  { Pilihan shortcut ada di halaman terakhir, di atas pilihan membuka launcher. }
  DesktopBox := TNewCheckBox.Create(WizardForm);
  DesktopBox.Parent := WizardForm.FinishedPage;
  DesktopBox.Caption := CustomMessage('DesktopShortcut');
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
    SuppressibleMsgBox(CustomMessage('CannotWrite'), mbError, MB_OK, IDOK);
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
