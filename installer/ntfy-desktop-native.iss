; Inno Setup 6 script for the per-user Windows installer (no admin rights needed).
; Build: ISCC.exe /DAppVersion=1.2.3 installer\ntfy-desktop-native.iss
; Expects the release exe at target\release\ntfy-desktop-native.exe (override with /DExePath=...).
; The installer lands in dist\ntfy-desktop-native-<version>-windows-x64-setup.exe.

#ifndef AppVersion
  #error Pass the version: ISCC.exe /DAppVersion=1.2.3 installer\ntfy-desktop-native.iss
#endif
#ifndef ExePath
  #define ExePath "..\target\release\ntfy-desktop-native.exe"
#endif

#define AppName "ntfy Desktop Native"
#define ExeName "ntfy-desktop-native.exe"
; Must match src/winapp.rs: Windows groups and names toasts by this ID.
#define Aumid "JamDevLab.NtfyDesktopNative"

[Setup]
; Fixed GUID: it identifies the install for upgrades and the uninstaller. Never change it.
AppId={{8AEAA93F-54C3-4B86-8C0D-A499ABB94D5E}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=JamDevLab
AppPublisherURL=https://github.com/JamDevLab/ntfy-desktop-native
AppSupportURL=https://github.com/JamDevLab/ntfy-desktop-native/issues
DefaultDirName={localappdata}\Programs\ntfy-desktop-native
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
LicenseFile=..\LICENSE
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\{#ExeName}
WizardStyle=modern
Compression=lzma2
SolidCompression=yes
OutputDir=..\dist
OutputBaseFilename=ntfy-desktop-native-{#AppVersion}-windows-x64-setup
; The Restart Manager misses a tray app with a hidden window, so [Code] ends it instead.
CloseApplications=no
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "german"; MessagesFile: "compiler:Languages\German.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#ExePath}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\THIRD-PARTY-NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
; AppUserModelID on the shortcut is what ties the toasts to the app name and icon.
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#ExeName}"; AppUserModelID: "{#Aumid}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#ExeName}"; AppUserModelID: "{#Aumid}"; Tasks: desktopicon

[Registry]
; The app writes this autostart value itself (Settings > General); remove it on uninstall.
; Config and message history in %APPDATA% and %LOCALAPPDATA% stay.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "ntfy-desktop-native"; ValueType: none; Flags: dontcreatekey uninsdeletevalue

[Run]
Filename: "{app}\{#ExeName}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent
; In-app update: the app started the silent setup with /UPDATE=1 and has quit, so start it again.
Filename: "{app}\{#ExeName}"; Parameters: "{code:UpdateParams}"; Flags: nowait; Check: IsAppUpdate

[Code]
function IsAppUpdate: Boolean;
begin
  Result := ExpandConstant('{param:UPDATE|0}') = '1';
end;

// The updated app keeps the data folder it was started with (--data-path).
function UpdateParams(Param: String): String;
begin
  Result := ExpandConstant('{param:DATAPATH|}');
  if Result = '' then
    exit;
  // A backslash before the closing quote would escape it, e.g. for D:\
  if Result[Length(Result)] = '\' then
    Result := Result + '.';
  Result := '--data-path "' + Result + '"';
end;

// Ends a running copy (it only hides to the tray on close) so its exe can be replaced or removed.
// No /T: an update is started by the app, so that would also end this setup.
procedure EndRunningApp;
var
  Code: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM {#ExeName}', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Sleep(500); // give Windows a moment to release the file
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  EndRunningApp;
  Result := '';
end;

function InitializeUninstall(): Boolean;
begin
  EndRunningApp;
  Result := True;
end;
