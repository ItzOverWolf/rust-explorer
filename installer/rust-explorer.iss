; Installer for Rust Explorer. Build it with installer\build.ps1.
#ifndef Version
  #error "Run installer\build.ps1, which passes the version and the program to pack."
#endif
#define Name "Rust Explorer"
#define Site "https://github.com/ItzOverWolf/rust-explorer"

[Setup]
; Never change this id: Windows uses it to recognise updates.
AppId={{7C1B6E0A-52D4-4E0B-9B7E-3A5D0C9E41F6}
AppName={#Name}
AppVersion={#Version}
AppVerName={#Name} {#Version}
AppPublisher=ItzOverWolf
AppPublisherURL={#Site}
AppSupportURL={#Site}
VersionInfoVersion={#Version}
; For this user only, so no administrator rights are needed.
PrivilegesRequired=lowest
DefaultDirName={autopf}\{#Name}
DisableDirPage=auto
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.22000
InfoBeforeFile=..\DISCLAIMER.txt
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\{#Name}.exe
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
OutputDir={#Out}
OutputBaseFilename=RustExplorerSetup-{#Version}

[Messages]
InfoBeforeLabel=Please read this before you continue.
InfoBeforeClickLabel=When you are ready, click Next.

[Tasks]
Name: desktopicon; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#Exe}"; DestDir: "{app}"; DestName: "{#Name}.exe"; Flags: ignoreversion
Source: "..\DISCLAIMER.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#Name}"; Filename: "{app}\{#Name}.exe"
Name: "{autodesktop}\{#Name}"; Filename: "{app}\{#Name}.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\{#Name}.exe"; Description: "{cm:LaunchProgram,{#Name}}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; The search list can be made again at any time. Settings stay, in case you come back.
Type: files; Name: "{localappdata}\RustExplorer\index-*"
Type: files; Name: "{localappdata}\RustExplorer\crash.txt"

[Code]
const
  WM_CLOSE = $0010;

function FindWindow(ClassName, Title: String): HWND;
  external 'FindWindowW@user32.dll stdcall';

{ Asks an open Rust Explorer to close by itself, so it can save its tabs and settings first.
  The class name keeps this away from other windows, such as File Explorer showing a folder with the same name. }
procedure CloseApp();
var
  W: HWND;
  I: Integer;
begin
  for I := 1 to 50 do
  begin
    W := FindWindow('Window Class', '{#Name}');
    if W = 0 then
      Exit;
    if I mod 25 = 1 then
      PostMessage(W, WM_CLOSE, 0, 0);
    Sleep(100);
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  CloseApp();
  Result := '';
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Code: Integer;
begin
  if Step = usUninstall then
  begin
    CloseApp();
    { Folders must open in File Explorer again before the program is gone. }
    Exec(ExpandConstant('{app}\{#Name}.exe'), '--folders off', '', SW_HIDE, ewWaitUntilTerminated, Code);
  end;
end;
