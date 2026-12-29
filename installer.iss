#define MyAppVersion "0.3.1"

[Setup]
AppName=Chronos
AppVersion={#MyAppVersion}
DefaultDirName={autopf}\Chronos
DefaultGroupName=Chronos
OutputDir=installer
OutputBaseFilename=Chronos-{#MyAppVersion}-x64-Setup
Compression=lzma2
SolidCompression=yes
ChangesAssociations=yes
AppPublisher=Chronos
UninstallDisplayIcon={app}\Chronos.exe
AppId={{96FE755A-5023-4363-919C-8E401CA069E7}}

[Files]
Source: "target\release\Chronos.exe"; DestDir: "{app}"
Source: "target\release\*.dll"; DestDir: "{app}"
Source: "icon.ico"; DestDir: "{app}"
Source: "LICENSE"; DestDir: "{app}"
Source: "licenses\*"; DestDir: "{app}\licenses"; Flags: recursesubdirs

[Icons]
Name: "{group}\Chronos"; Filename: "{app}\Chronos.exe"; IconFilename: "{app}\icon.ico"
Name: "{commondesktop}\Chronos"; Filename: "{app}\Chronos.exe"; IconFilename: "{app}\icon.ico"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "デスクトップにショートカットを作成する"; GroupDescription: "ショートカット:"; Flags: unchecked

[Code]
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  ConfigDir: String;
begin
  if CurUninstallStep = usPostUninstall then
  begin
    ConfigDir := ExpandConstant('{userappdata}\Chronos');
    if DirExists(ConfigDir) then
    begin
      if MsgBox('設定ファイルも削除しますか？' + #13#10 +
                '（削除すると、すべての設定が失われます）',
                mbConfirmation, MB_YESNO) = IDYES then
      begin
        DelTree(ConfigDir, True, True, True);
      end;
    end;
  end;
end;

[Registry]
; ProgID登録
Root: HKCU; Subkey: "Software\Classes\Chronos.mp4";   ValueType: string; ValueName: ""; ValueData: "MP4 Video File (Chronos)"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Chronos.mkv";   ValueType: string; ValueName: ""; ValueData: "MKV Video File (Chronos)"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Chronos.ts";    ValueType: string; ValueName: ""; ValueData: "TS Video File (Chronos)"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Chronos.avi";   ValueType: string; ValueName: ""; ValueData: "AVI Video File (Chronos)"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Chronos.mov";   ValueType: string; ValueName: ""; ValueData: "MOV Video File (Chronos)"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Chronos.wmv";   ValueType: string; ValueName: ""; ValueData: "WMV Video File (Chronos)"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Chronos.flv";   ValueType: string; ValueName: ""; ValueData: "FLV Video File (Chronos)"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Chronos.webm";  ValueType: string; ValueName: ""; ValueData: "WEBM Video File (Chronos)"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Chronos.m4v";   ValueType: string; ValueName: ""; ValueData: "M4V Video File (Chronos)"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Chronos.mpeg";  ValueType: string; ValueName: ""; ValueData: "MPEG Video File (Chronos)"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Chronos.mpg";   ValueType: string; ValueName: ""; ValueData: "MPG Video File (Chronos)"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Chronos.m2ts";  ValueType: string; ValueName: ""; ValueData: "M2TS Video File (Chronos)"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Chronos.mxf";   ValueType: string; ValueName: ""; ValueData: "MXF Video File (Chronos)"; Flags: uninsdeletekey

; openコマンド登録
Root: HKCU; Subkey: "Software\Classes\Chronos.mp4\shell\open\command";   ValueType: string; ValueName: ""; ValueData: """{app}\Chronos.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\Chronos.mkv\shell\open\command";   ValueType: string; ValueName: ""; ValueData: """{app}\Chronos.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\Chronos.ts\shell\open\command";    ValueType: string; ValueName: ""; ValueData: """{app}\Chronos.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\Chronos.avi\shell\open\command";   ValueType: string; ValueName: ""; ValueData: """{app}\Chronos.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\Chronos.mov\shell\open\command";   ValueType: string; ValueName: ""; ValueData: """{app}\Chronos.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\Chronos.wmv\shell\open\command";   ValueType: string; ValueName: ""; ValueData: """{app}\Chronos.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\Chronos.flv\shell\open\command";   ValueType: string; ValueName: ""; ValueData: """{app}\Chronos.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\Chronos.webm\shell\open\command";  ValueType: string; ValueName: ""; ValueData: """{app}\Chronos.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\Chronos.m4v\shell\open\command";   ValueType: string; ValueName: ""; ValueData: """{app}\Chronos.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\Chronos.mpeg\shell\open\command";  ValueType: string; ValueName: ""; ValueData: """{app}\Chronos.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\Chronos.mpg\shell\open\command";   ValueType: string; ValueName: ""; ValueData: """{app}\Chronos.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\Chronos.m2ts\shell\open\command";  ValueType: string; ValueName: ""; ValueData: """{app}\Chronos.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\Chronos.mxf\shell\open\command";   ValueType: string; ValueName: ""; ValueData: """{app}\Chronos.exe"" ""%1"""

; 拡張子との関連付け
Root: HKCU; Subkey: "Software\Classes\.mp4";   ValueType: string; ValueName: ""; ValueData: "Chronos.mp4"
Root: HKCU; Subkey: "Software\Classes\.mkv";   ValueType: string; ValueName: ""; ValueData: "Chronos.mkv"
Root: HKCU; Subkey: "Software\Classes\.ts";    ValueType: string; ValueName: ""; ValueData: "Chronos.ts"
Root: HKCU; Subkey: "Software\Classes\.avi";   ValueType: string; ValueName: ""; ValueData: "Chronos.avi"
Root: HKCU; Subkey: "Software\Classes\.mov";   ValueType: string; ValueName: ""; ValueData: "Chronos.mov"
Root: HKCU; Subkey: "Software\Classes\.wmv";   ValueType: string; ValueName: ""; ValueData: "Chronos.wmv"
Root: HKCU; Subkey: "Software\Classes\.flv";   ValueType: string; ValueName: ""; ValueData: "Chronos.flv"
Root: HKCU; Subkey: "Software\Classes\.webm";  ValueType: string; ValueName: ""; ValueData: "Chronos.webm"
Root: HKCU; Subkey: "Software\Classes\.m4v";   ValueType: string; ValueName: ""; ValueData: "Chronos.m4v"
Root: HKCU; Subkey: "Software\Classes\.mpeg";  ValueType: string; ValueName: ""; ValueData: "Chronos.mpeg"
Root: HKCU; Subkey: "Software\Classes\.mpg";   ValueType: string; ValueName: ""; ValueData: "Chronos.mpg"
Root: HKCU; Subkey: "Software\Classes\.m2ts";  ValueType: string; ValueName: ""; ValueData: "Chronos.m2ts"
Root: HKCU; Subkey: "Software\Classes\.mxf";   ValueType: string; ValueName: ""; ValueData: "Chronos.mxf"

; RegisteredApplications
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "Chronos"; ValueData: "Software\Clients\Media\Chronos\Capabilities"

; Capabilities
Root: HKCU; Subkey: "Software\Clients\Media\Chronos\Capabilities"; ValueType: string; ValueName: "ApplicationName";        ValueData: "Chronos"
Root: HKCU; Subkey: "Software\Clients\Media\Chronos\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "media Player"
Root: HKCU; Subkey: "Software\Clients\Media\Chronos\Capabilities\FileAssociations"; ValueType: string; ValueName: ".mp4";   ValueData: "Chronos.mp4"
Root: HKCU; Subkey: "Software\Clients\Media\Chronos\Capabilities\FileAssociations"; ValueType: string; ValueName: ".mkv";   ValueData: "Chronos.mkv"
Root: HKCU; Subkey: "Software\Clients\Media\Chronos\Capabilities\FileAssociations"; ValueType: string; ValueName: ".ts";    ValueData: "Chronos.ts"
Root: HKCU; Subkey: "Software\Clients\Media\Chronos\Capabilities\FileAssociations"; ValueType: string; ValueName: ".avi";   ValueData: "Chronos.avi"
Root: HKCU; Subkey: "Software\Clients\Media\Chronos\Capabilities\FileAssociations"; ValueType: string; ValueName: ".mov";   ValueData: "Chronos.mov"
Root: HKCU; Subkey: "Software\Clients\Media\Chronos\Capabilities\FileAssociations"; ValueType: string; ValueName: ".wmv";   ValueData: "Chronos.wmv"
Root: HKCU; Subkey: "Software\Clients\Media\Chronos\Capabilities\FileAssociations"; ValueType: string; ValueName: ".flv";   ValueData: "Chronos.flv"
Root: HKCU; Subkey: "Software\Clients\Media\Chronos\Capabilities\FileAssociations"; ValueType: string; ValueName: ".webm";  ValueData: "Chronos.webm"
Root: HKCU; Subkey: "Software\Clients\Media\Chronos\Capabilities\FileAssociations"; ValueType: string; ValueName: ".m4v";   ValueData: "Chronos.m4v"
Root: HKCU; Subkey: "Software\Clients\Media\Chronos\Capabilities\FileAssociations"; ValueType: string; ValueName: ".mpeg";  ValueData: "Chronos.mpeg"
Root: HKCU; Subkey: "Software\Clients\Media\Chronos\Capabilities\FileAssociations"; ValueType: string; ValueName: ".mpg";   ValueData: "Chronos.mpg"
Root: HKCU; Subkey: "Software\Clients\Media\Chronos\Capabilities\FileAssociations"; ValueType: string; ValueName: ".m2ts";  ValueData: "Chronos.m2ts"
Root: HKCU; Subkey: "Software\Clients\Media\Chronos\Capabilities\FileAssociations"; ValueType: string; ValueName: ".mxf";   ValueData: "Chronos.mxf"
Root: HKCU; Subkey: "Software\Clients\Media\Chronos\Capabilities"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: "{app}\Chronos.exe,0"

; アイコン登録（各ProgIDに追加）
Root: HKCU; Subkey: "Software\Classes\Chronos.mp4\DefaultIcon";  ValueType: string; ValueName: ""; ValueData: "{app}\Chronos.exe,0"
Root: HKCU; Subkey: "Software\Classes\Chronos.mkv\DefaultIcon";  ValueType: string; ValueName: ""; ValueData: "{app}\Chronos.exe,0"
Root: HKCU; Subkey: "Software\Classes\Chronos.ts\DefaultIcon";   ValueType: string; ValueName: ""; ValueData: "{app}\Chronos.exe,0"
Root: HKCU; Subkey: "Software\Classes\Chronos.avi\DefaultIcon";  ValueType: string; ValueName: ""; ValueData: "{app}\Chronos.exe,0"
Root: HKCU; Subkey: "Software\Classes\Chronos.mov\DefaultIcon";  ValueType: string; ValueName: ""; ValueData: "{app}\Chronos.exe,0"
Root: HKCU; Subkey: "Software\Classes\Chronos.wmv\DefaultIcon";  ValueType: string; ValueName: ""; ValueData: "{app}\Chronos.exe,0"
Root: HKCU; Subkey: "Software\Classes\Chronos.flv\DefaultIcon";  ValueType: string; ValueName: ""; ValueData: "{app}\Chronos.exe,0"
Root: HKCU; Subkey: "Software\Classes\Chronos.webm\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\Chronos.exe,0"
Root: HKCU; Subkey: "Software\Classes\Chronos.m4v\DefaultIcon";  ValueType: string; ValueName: ""; ValueData: "{app}\Chronos.exe,0"
Root: HKCU; Subkey: "Software\Classes\Chronos.mpeg\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\Chronos.exe,0"
Root: HKCU; Subkey: "Software\Classes\Chronos.mpg\DefaultIcon";  ValueType: string; ValueName: ""; ValueData: "{app}\Chronos.exe,0"
Root: HKCU; Subkey: "Software\Classes\Chronos.m2ts\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\Chronos.exe,0"
Root: HKCU; Subkey: "Software\Classes\Chronos.mxf\DefaultIcon";  ValueType: string; ValueName: ""; ValueData: "{app}\Chronos.exe,0"