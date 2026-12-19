; Adapted from OxyLayer for the OxyShape installer.
#ifndef AppVersion
  #error Pass AppVersion from the workspace manifest
#endif
#ifndef SourceDir
  #define SourceDir "..\..\target\x86_64-pc-windows-msvc\dist"
#endif
#if Pos("-", AppVersion) > 0
  #define WinVersion Copy(AppVersion, 1, Pos("-", AppVersion) - 1)
#else
  #define WinVersion AppVersion
#endif
#define RepoRoot "..\.."
#define Repository "https://github.com/crisprintsstuff/OxyShape"

[Setup]
AppId={{92471753-B892-4BDE-BF65-F636AA5BF0CF}
AppName=OxyShape
AppVersion={#AppVersion}
AppPublisher=The OxyShape Contributors
AppPublisherURL={#Repository}
AppSupportURL={#Repository}/issues
AppUpdatesURL={#Repository}/releases
VersionInfoVersion={#WinVersion}.0
VersionInfoProductName=OxyShape
DefaultDirName={autopf}\OxyShape
DisableDirPage=no
DefaultGroupName=OxyShape
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
SetupIconFile={#RepoRoot}\packaging\icons\oxyshape.ico
UninstallDisplayIcon={app}\oxyshape.ico
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
OutputDir={#RepoRoot}\dist
OutputBaseFilename=OxyShape-{#AppVersion}-windows-x86_64-setup

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceDir}\oxyshape.exe"; DestDir: "{app}"; DestName: "OxyShape.exe"; Flags: ignoreversion
Source: "{#RepoRoot}\packaging\icons\oxyshape.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoRoot}\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoRoot}\LICENSE-MIT"; DestDir: "{app}"; DestName: "LICENSE-MIT.txt"; Flags: ignoreversion
Source: "{#RepoRoot}\LICENSE-APACHE"; DestDir: "{app}"; DestName: "LICENSE-APACHE.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\OxyShape"; Filename: "{app}\OxyShape.exe"; IconFilename: "{app}\oxyshape.ico"; WorkingDir: "{app}"
Name: "{autodesktop}\OxyShape"; Filename: "{app}\OxyShape.exe"; IconFilename: "{app}\oxyshape.ico"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\OxyShape.exe"; Description: "{cm:LaunchProgram,OxyShape}"; Flags: nowait postinstall skipifsilent
