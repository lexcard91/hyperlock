#ifndef MyAppVersion
  #define MyAppVersion "0.2.1"
#endif

[Setup]
AppId={{7A9C3B4D-2E8A-4D5A-9F1B-4C7D2E9B1104}
AppName=Hyperlock
AppVersion={#MyAppVersion}
AppVerName=Hyperlock {#MyAppVersion}
AppPublisher=Hyperlock
DefaultDirName={localappdata}\Hyperlock
DefaultGroupName=Hyperlock
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
LicenseFile=..\..\LICENSE
OutputDir=..\..\dist
OutputBaseFilename=Hyperlock-{#MyAppVersion}-windows-x64-setup
SetupIconFile=..\..\apps\hyperlock\assets\hyperlock.ico
UninstallDisplayIcon={app}\hyperlock.ico
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Languages]
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "autostart"; Description: "Iniciar Hyperlock automáticamente al encender Windows"; GroupDescription: "Opciones:"
Name: "desktopicon"; Description: "Crear acceso directo en el Escritorio"; GroupDescription: "Opciones:"; Flags: unchecked

[Files]
Source: "..\..\target\release\hyperlock.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\target\release\hyperlock-helper.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\apps\hyperlock\assets\hyperlock.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Hyperlock"; Filename: "{app}\hyperlock.exe"; IconFilename: "{app}\hyperlock.ico"
Name: "{autodesktop}\Hyperlock"; Filename: "{app}\hyperlock.exe"; IconFilename: "{app}\hyperlock.ico"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Hyperlock"; ValueData: """{app}\hyperlock.exe"""; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\hyperlock.exe"; Description: "Abrir Hyperlock ahora"; Flags: nowait postinstall skipifsilent
