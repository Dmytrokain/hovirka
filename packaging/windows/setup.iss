; Installs for the current user only, so no administrator rights are needed. Built by build.ps1.
#define App "Hovirka"
#define Exe "hovirka.exe"
; Its name up to version 2.0. AppId stays the same, so this updates it, in the folder it was in.
#define OldApp "TinyASR Dictate"
#define OldExe "tinyasr-dictate.exe"
#define Version GetVersionNumbersString("..\..\target\release\" + Exe)

[Setup]
AppId={{6E0B2B0C-6B0E-4E63-9B0B-3C5B8E1F7A42}
AppName={#App}
AppVersion={#Version}
AppVerName={#App}
AppPublisher=Dmytrokain
DefaultDirName={autopf}\{#App}
DisableDirPage=auto
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir=..\..\dist
OutputBaseFilename=Hovirka-Setup
SetupIconFile=..\..\res\app.ico
UninstallDisplayIcon={app}\{#Exe}
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
; The app is asked to quit in PrepareToInstall instead.
CloseApplications=no

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "uk"; MessagesFile: "compiler:Languages\Ukrainian.isl"

[CustomMessages]
en.Autostart=Start with Windows
uk.Autostart=Запускати разом із Windows

[Tasks]
Name: "autostart"; Description: "{cm:Autostart}"

[Files]
Source: "..\..\target\release\{#Exe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\THIRD_PARTY_LICENSES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\NOTICE"; DestDir: "{app}"; DestName: "NOTICE.txt"; Flags: ignoreversion
Source: "..\..\target\winsparkle-0.9.4\WinSparkle.dll"; DestDir: "{app}"; Flags: ignoreversion

[InstallDelete]
Type: files; Name: "{app}\{#OldExe}"
Type: files; Name: "{autoprograms}\{#OldApp}.lnk"

[Icons]
Name: "{autoprograms}\{#App}"; Filename: "{app}\{#Exe}"

[Registry]
; The same value the app's own "Start with Windows" setting uses.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "{#App}"; ValueData: """{app}\{#Exe}"""; Tasks: autostart

[Run]
; Also after a quiet install, which is how updates are installed, so the app is back right away.
Filename: "{app}\{#Exe}"; Description: "{cm:LaunchProgram,{#App}}"; Flags: nowait postinstall

[UninstallRun]
Filename: "{app}\{#Exe}"; Parameters: "--quit"; RunOnceId: "Quit"

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  Result := '';
  if FileExists(ExpandConstant('{app}\{#Exe}')) then
    Exec(ExpandConstant('{app}\{#Exe}'), '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
  if FileExists(ExpandConstant('{app}\{#OldExe}')) then
    Exec(ExpandConstant('{app}\{#OldExe}'), '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
end;

{ "Start with Windows" from before the new name: the same choice, for the new program. }
procedure CurStepChanged(Step: TSetupStep);
var
  Value: String;
begin
  if (Step = ssPostInstall) and RegQueryStringValue(HKCU, RunKey, '{#OldApp}', Value) then
    if CompareText(Value, '"' + ExpandConstant('{app}\{#OldExe}') + '"') = 0 then
    begin
      RegWriteStringValue(HKCU, RunKey, '{#App}', '"' + ExpandConstant('{app}\{#Exe}') + '"');
      RegDeleteValue(HKCU, RunKey, '{#OldApp}');
    end;
end;

{ Remove "Start with Windows" however it was switched on, but only if it starts this copy. }
procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Value: String;
begin
  if (Step = usPostUninstall) and RegQueryStringValue(HKCU, RunKey, '{#App}', Value) then
    if CompareText(Value, '"' + ExpandConstant('{app}\{#Exe}') + '"') = 0 then
      RegDeleteValue(HKCU, RunKey, '{#App}');
end;
