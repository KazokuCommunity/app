[Setup]
AppId=Kazoku.ZokuLauncher
AppName=ZokuLauncher
AppVersion={#Version}
DefaultDirName={localappdata}\Programs\Kazoku
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
Compression=lzma2
OutputDir=..\..\out
OutputBaseFilename=ZokuLauncher-windows-x86_64
UninstallDisplayIcon={app}\{#Version}\zoku-launcher.exe

[Files]
Source: "..\..\zoku-launcher\target\release\zoku-launcher.exe"; DestDir: "{app}\{#Version}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\ZokuLauncher"; Filename: "{app}\{#Version}\zoku-launcher.exe"
