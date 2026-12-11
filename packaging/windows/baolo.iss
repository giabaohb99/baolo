; Inno Setup 6 installer script for BaoLo (Windows x64 user-level install — zero UAC required)
; Installed into %LOCALAPPDATA%\Programs\Baolo so the built-in Rust auto-updater can swap binaries
; seamlessly without Administrator elevation prompts.

#ifndef MyAppVersion
  #define MyAppVersion "1.0.1"
#endif

[Setup]
AppId={{B4010A10-5C1E-4E7B-9A2D-7F3C61D0B4A1}
AppName=BaoLo
AppVersion={#MyAppVersion}
AppVerName=BaoLo {#MyAppVersion}
AppPublisher=BaoLo Contributors
AppPublisherURL=https://github.com/giabaohb99/baolo
AppSupportURL=https://github.com/giabaohb99/baolo/issues
AppUpdatesURL=https://github.com/giabaohb99/baolo/releases
DefaultDirName={autopf}\Baolo
DefaultGroupName=BaoLo
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\..\dist
OutputBaseFilename=BaoLo-Setup-x64
SetupIconFile=..\..\assets\baolo.ico
UninstallDisplayIcon={app}\baolo.exe
UninstallDisplayName=BaoLo
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\..\target\release\baolo.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\assets\baolo.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\assets\baolo.png"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
; ffmpeg 9.1 (GPLv3, gyan.dev) đặt cạnh baolo.exe để phát video, gọi video và âm báo chạy ngay.
Source: "ffmpeg\*"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\BaoLo"; Filename: "{app}\baolo.exe"; IconFilename: "{app}\baolo.ico"
; Hồ sơ thứ hai: dữ liệu và phiên đăng nhập riêng, chạy song song với hồ sơ chính.
Name: "{autoprograms}\BaoLo (tài khoản 2)"; Filename: "{app}\baolo.exe"; Parameters: "--profile 2"; IconFilename: "{app}\baolo.ico"
Name: "{autodesktop}\BaoLo"; Filename: "{app}\baolo.exe"; IconFilename: "{app}\baolo.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\baolo.exe"; Description: "{cm:LaunchProgram,BaoLo}"; Flags: nowait postinstall skipifsilent
