#ifndef MyAppVersion
  #define MyAppVersion "0.4.1"
#endif

[Setup]
AppId={{7A9C3B4D-2E8A-4D5A-9F1B-4C7D2E9B1104}
AppName=Hyperlock
AppVersion={#MyAppVersion}
AppVerName=Hyperlock {#MyAppVersion}
AppPublisher=Hyperlock Open Source
DefaultDirName={autopf}\Hyperlock
DefaultGroupName=Hyperlock
DisableProgramGroupPage=yes
PrivilegesRequired=admin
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
Source: "..\..\crates\hyperlock-core\data\presets\*.txt"; DestDir: "{app}\presets"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Hyperlock"; Filename: "{app}\hyperlock.exe"; IconFilename: "{app}\hyperlock.ico"
Name: "{autodesktop}\Hyperlock"; Filename: "{app}\hyperlock.exe"; IconFilename: "{app}\hyperlock.ico"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Hyperlock"; ValueData: """{app}\hyperlock.exe"""; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\hyperlock.exe"; Description: "Abrir Hyperlock ahora"; Flags: nowait postinstall skipifsilent

[Code]
procedure RemoveFileIfExists(const FilePath: string);
begin
  if FileExists(FilePath) then
    DeleteFile(FilePath);
end;

procedure CleanupLegacyLocalAppDataInstall();
var
  LegacyDir: string;
  UserProgramsShortcut: string;
  UserDesktopShortcut: string;
  LegacyRunValue: string;
  NewExeValue: string;
begin
  { NOTE: %LOCALAPPDATA%\hyperlock also holds user operational state (hyperlock.db,
    dnd-state.json, hyperlock.log, updates\). Never delete that directory or any
    user data files — remove only legacy binaries, uninstaller files, and shortcuts. }
  LegacyDir := ExpandConstant('{localappdata}\Hyperlock');
  if DirExists(LegacyDir) then
  begin
    RemoveFileIfExists(LegacyDir + '\hyperlock.exe');
    RemoveFileIfExists(LegacyDir + '\hyperlock-helper.exe');
    RemoveFileIfExists(LegacyDir + '\hyperlock.ico');
    RemoveFileIfExists(LegacyDir + '\unins000.exe');
    RemoveFileIfExists(LegacyDir + '\unins000.dat');
    RemoveFileIfExists(LegacyDir + '\unins000.msg');
  end;

  UserProgramsShortcut := ExpandConstant('{userprograms}\Hyperlock.lnk');
  RemoveFileIfExists(UserProgramsShortcut);
  UserDesktopShortcut := ExpandConstant('{userdesktop}\Hyperlock.lnk');
  RemoveFileIfExists(UserDesktopShortcut);

  { Remove old per-user HKCU Uninstall entry from v0.4.0 and earlier (now HKLM). }
  RegDeleteKeyIncludingSubkeys(
    HKEY_CURRENT_USER,
    'Software\Microsoft\Windows\CurrentVersion\Uninstall\{7A9C3B4D-2E8A-4D5A-9F1B-4C7D2E9B1104}_is1'
  );

  { If autostart already pointed to the legacy %LOCALAPPDATA% path, update it to Program Files. }
  if RegQueryStringValue(
    HKEY_CURRENT_USER,
    'Software\Microsoft\Windows\CurrentVersion\Run',
    'Hyperlock',
    LegacyRunValue
  ) then
  begin
    if Pos(Lowercase(LegacyDir), Lowercase(LegacyRunValue)) > 0 then
    begin
      NewExeValue := '"' + ExpandConstant('{app}\hyperlock.exe') + '"';
      RegWriteStringValue(
        HKEY_CURRENT_USER,
        'Software\Microsoft\Windows\CurrentVersion\Run',
        'Hyperlock',
        NewExeValue
      );
    end;
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
    CleanupLegacyLocalAppDataInstall();
end;
