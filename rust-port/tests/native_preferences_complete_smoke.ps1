param([string]$Exe=(Join-Path $PSScriptRoot '../target/release/NoteX.exe'),[ValidateSet('english','arabic')][string]$Locale='english')
$ErrorActionPreference='Stop'
$scriptDirectory=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot ../target/verification/preferences-functional))
New-Item -ItemType Directory -Path $scriptDirectory -Force | Out-Null
$verificationRoot=Join-Path $scriptDirectory ('gui-'+$Locale+'-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $verificationRoot | Out-Null
[IO.File]::WriteAllText((Join-Path $verificationRoot 'locale.json'),('"'+$Locale+'"'))
$catalog=Get-Content (Join-Path $PSScriptRoot ../src/preferences_catalog.json) -Raw | ConvertFrom-Json
Add-Type @'
using System;using System.Text;using System.Runtime.InteropServices;
public static class PrefGui {
[StructLayout(LayoutKind.Sequential)]public struct PT{public int x,y;}
[DllImport("user32.dll")]static extern bool SetForegroundWindow(IntPtr w);
[DllImport("user32.dll")]static extern IntPtr GetForegroundWindow();
[DllImport("user32.dll")]static extern bool ClientToScreen(IntPtr w,ref PT p);
[DllImport("user32.dll")]static extern bool SetCursorPos(int x,int y);
[DllImport("user32.dll")]static extern IntPtr WindowFromPoint(PT p);
[DllImport("user32.dll")]static extern void keybd_event(byte key,byte scan,uint flags,UIntPtr extra);
[DllImport("user32.dll")]static extern void mouse_event(uint flags,uint x,uint y,uint data,UIntPtr extra);
[DllImport("kernel32.dll")]static extern uint GetCurrentThreadId();
[DllImport("user32.dll")]static extern bool AttachThreadInput(uint from,uint to,bool attach);
[DllImport("user32.dll")]static extern bool ShowWindow(IntPtr w,int command);
[DllImport("user32.dll")]static extern bool BringWindowToTop(IntPtr w);
public static void CtrlDoubleClick(IntPtr main,IntPtr editor,int x,int y){
 uint ignored;var current=GetCurrentThreadId();var foreground=GetWindowThreadProcessId(GetForegroundWindow(),out ignored);var target=GetWindowThreadProcessId(main,out ignored);
 bool a=foreground!=0&&foreground!=current&&AttachThreadInput(current,foreground,true);bool b=target!=current&&target!=foreground&&AttachThreadInput(current,target,true);
 try{
 ShowWindow(main,9);BringWindowToTop(main);SetForegroundWindow(main);System.Threading.Thread.Sleep(100);if(GetForegroundWindow()!=main)throw new Exception("Owned test window is not foreground; no real input sent (foreground="+GetForegroundWindow()+", main="+main+")");
 var p=new PT{x=x,y=y};if(!ClientToScreen(editor,ref p)||!SetCursorPos(p.x,p.y)||WindowFromPoint(p)!=editor)throw new Exception("Owned editor click point is obscured; no real input sent");
 keybd_event(0x11,0,0,UIntPtr.Zero);try{mouse_event(2,0,0,0,UIntPtr.Zero);mouse_event(4,0,0,0,UIntPtr.Zero);System.Threading.Thread.Sleep(60);mouse_event(2,0,0,0,UIntPtr.Zero);mouse_event(4,0,0,0,UIntPtr.Zero);System.Threading.Thread.Sleep(100);}finally{mouse_event(4,0,0,0,UIntPtr.Zero);keybd_event(0x11,0,2,UIntPtr.Zero);}
 }finally{if(b)AttachThreadInput(current,target,false);if(a)AttachThreadInput(current,foreground,false);}
}

[DllImport("user32.dll")]public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr value);
[DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr w,EnumProc e,IntPtr p);
[DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern int GetClassNameW(IntPtr w,StringBuilder s,int n);
[StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)] public struct LF {public int height,width,esc,orientation,weight;public byte italic,underline,strike,charset,output,clip,quality,pitch;[MarshalAs(UnmanagedType.ByValTStr,SizeConst=32)]public string face;}
[DllImport("gdi32.dll",CharSet=CharSet.Unicode)]static extern int GetObjectW(IntPtr h,int n,out LF font);
public static string FontFace(IntPtr w){var h=SendMessageW(w,0x31,IntPtr.Zero,IntPtr.Zero);LF font;return GetObjectW(h,Marshal.SizeOf<LF>(),out font)>0?font.face:"";}
public static IntPtr Editor(IntPtr owner){IntPtr result=IntPtr.Zero;EnumChildWindows(owner,(w,p)=>{var c=new StringBuilder(64);GetClassNameW(w,c,64);if(c.ToString()=="Scintilla"&&IsWindowVisible(w)){result=w;return false;}return true;},IntPtr.Zero);return result;}

public delegate bool EnumProc(IntPtr w,IntPtr p);
[DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc e,IntPtr p);
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr w,out uint p);
[DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr w,int id);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr w);
[DllImport("user32.dll")] public static extern bool IsWindowEnabled(IntPtr w);
[DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr w,uint m,IntPtr a,IntPtr b);
[DllImport("user32.dll")] public static extern IntPtr SendMessageW(IntPtr w,uint m,IntPtr a,IntPtr b);
[DllImport("user32.dll",EntryPoint="SendMessageW",CharSet=CharSet.Unicode)] public static extern IntPtr TextMessage(IntPtr w,uint m,IntPtr a,StringBuilder b);
[DllImport("user32.dll",EntryPoint="SendMessageW",CharSet=CharSet.Unicode)] public static extern IntPtr SendText(IntPtr w,uint m,IntPtr a,string s);
[DllImport("user32.dll")] public static extern long GetWindowLongPtrW(IntPtr w,int i);
public static IntPtr Find(uint pid,int control){IntPtr found=IntPtr.Zero;EnumWindows((w,p)=>{uint id;GetWindowThreadProcessId(w,out id);var cls=new StringBuilder(64);GetClassNameW(w,cls,64);if(id==pid&&IsWindowVisible(w)&&(control==0||(cls.ToString()=="#32770"&&GetDlgItem(w,control)!=IntPtr.Zero))){found=w;return false;}return true;},IntPtr.Zero);return found;}
}
'@
[void][PrefGui]::SetThreadDpiAwarenessContext([IntPtr](-4))

function Wait-Dialog([int]$Control) {
 for($n=0;$n -lt 150;$n++){$w=[PrefGui]::Find($process.Id,$Control);if($w -ne [IntPtr]::Zero){return $w};Start-Sleep -Milliseconds 50}
 throw "Timed out waiting for control $Control"
}
function Cmd($w,[int]$id){[void][PrefGui]::PostMessageW($w,0x111,[IntPtr]$id,[IntPtr]::Zero);Start-Sleep -Milliseconds 120}
function Categories{Cmd $main 48011;$p=Wait-Dialog 1251;Cmd $p 1251;$c=Wait-Dialog 1450;return @($p,$c)}
function Set-Category($w,[int]$index){
 $combo=[PrefGui]::GetDlgItem($w,1450);[void][PrefGui]::SendMessageW($combo,0x14E,[IntPtr]$index,[IntPtr]::Zero)
 [void][PrefGui]::PostMessageW($w,0x111,[IntPtr](1450 -bor (1 -shl 16)),[IntPtr]::Zero);Start-Sleep -Milliseconds 80
}
function Value-Text($w,[int]$index){$text=[Text.StringBuilder]::new(8192);[void][PrefGui]::TextMessage([PrefGui]::GetDlgItem($w,1451),0x189,[IntPtr]$index,$text);return $text.ToString()}
function Edit-Field($w,[string]$target,[string]$path,[string]$value,[switch]$Choice){
 for($p=0;$p -lt $catalog.Count;$p++){for($i=0;$i -lt $catalog[$p].fields.Count;$i++){
  $f=$catalog[$p].fields[$i];if($f.target -eq $target -and $f.path -eq $path){
   Set-Category $w $p;[void][PrefGui]::SendMessageW([PrefGui]::GetDlgItem($w,1451),0x186,[IntPtr]$i,[IntPtr]::Zero)
   Cmd $w 1452;$prompt=Wait-Dialog 1000;$fieldControl=[PrefGui]::GetDlgItem($prompt,1000)
   if($Choice){[void][PrefGui]::SendMessageW($fieldControl,0x14E,[IntPtr]([int]$value),[IntPtr]::Zero)}else{
    if([PrefGui]::SendText($fieldControl,0xC,[IntPtr]::Zero,$value) -eq [IntPtr]::Zero){throw "WM_SETTEXT rejected $path"}
    $readback=[Text.StringBuilder]::new(32768);[void][PrefGui]::TextMessage($fieldControl,0xD,[IntPtr]32768,$readback);if($readback.ToString() -ne $value){throw "Text edit readback differs for $path"}
   }
   Cmd $prompt 1;return
  }
 }}
 throw "Missing field $target$path"
}
function Invoke-FieldAction($w,[string]$target,[string]$path){
 for($p=0;$p -lt $catalog.Count;$p++){for($i=0;$i -lt $catalog[$p].fields.Count;$i++){if($catalog[$p].fields[$i].target -eq $target -and $catalog[$p].fields[$i].path -eq $path){Set-Category $w $p;[void][PrefGui]::SendMessageW([PrefGui]::GetDlgItem($w,1451),0x186,[IntPtr]$i,[IntPtr]::Zero);Cmd $w 1452;return}}};throw "Missing action $path"
}
function Select-GlobalOverride($style){
 $languages=[PrefGui]::GetDlgItem($style,1101);[void][PrefGui]::SendMessageW($languages,0x14E,[IntPtr]::Zero,[IntPtr]::Zero)
 [void][PrefGui]::PostMessageW($style,0x111,[IntPtr](1101 -bor (1 -shl 16)),[IntPtr]::Zero);Start-Sleep -Milliseconds 100
 $list=[PrefGui]::GetDlgItem($style,1102);$count=[PrefGui]::SendMessageW($list,0x18B,[IntPtr]::Zero,[IntPtr]::Zero).ToInt32();$found=-1
 for($i=0;$i -lt $count;$i++){$name=[Text.StringBuilder]::new(1024);[void][PrefGui]::TextMessage($list,0x189,[IntPtr]$i,$name);if($name.ToString() -ieq 'Global override'){$found=$i;break}}
 if($found -lt 0){throw 'Global override style is not exposed'}
 [void][PrefGui]::SendMessageW($list,0x186,[IntPtr]$found,[IntPtr]::Zero)
 [void][PrefGui]::PostMessageW($style,0x111,[IntPtr](1102 -bor (1 -shl 16)),[IntPtr]::Zero);Start-Sleep -Milliseconds 100
 if(![PrefGui]::IsWindowVisible([PrefGui]::GetDlgItem($style,1130))){throw 'Style-to-Preferences action is not visible for Global override'}
}
function Editor-Snapshot($w){$length=Sci $w 2006;$bytes=for($i=0;$i -lt $length;$i++){Sci $w 2007 $i};return ([ordered]@{document=(Sci $w 2357);length=$length;bytes=@($bytes);undo_actions=(Sci $w 2790);undo_current=(Sci $w 2798);undo_savepoint=(Sci $w 2792);can_undo=(Sci $w 2174);can_redo=(Sci $w 2016)}|ConvertTo-Json -Compress)}
function Sci($w,[int]$m,[long]$a=0,[long]$b=0){return [PrefGui]::SendMessageW($w,$m,[IntPtr]$a,[IntPtr]$b).ToInt64()}
function Reset-Editor($w){[void](Sci $w 2004);[void](Sci $w 2175);[void](Sci $w 2014)}
$process=Start-Process -FilePath $Exe -ArgumentList @('--multi-instance','--no-session','--profile',('"'+$verificationRoot+'"')) -WindowStyle Hidden -PassThru
 $scenarioFailure=$null
$evidence=$null
try{
 $main=Wait-Dialog 0;$pair=Categories;$parent=$pair[0];$category=$pair[1];$pageEvidence=@()
 for($i=0;$i -lt $catalog.Count;$i++){
  Set-Category $category $i;$actual=[PrefGui]::SendMessageW([PrefGui]::GetDlgItem($category,1451),0x18B,[IntPtr]::Zero,[IntPtr]::Zero).ToInt32()
  if($actual -ne $catalog[$i].fields.Count){throw "Page $i count $actual differs from catalog"}
  $pageEvidence+=@{tag=$catalog[$i].tag;fields=$actual;first=(Value-Text $category 0)}
 }
 if($Locale -eq 'arabic' -and ([PrefGui]::GetWindowLongPtrW($category,-20) -band 0x400000) -eq 0){throw 'Arabic category dialog does not have RTL layout'}
 Edit-Field $category extra /dialog_font 'Consolas';Cmd $category 1;Cmd $parent 2
 if(Test-Path (Join-Path $verificationRoot 'preferences-extra.json')){throw 'Parent Cancel persisted nested category changes'}
 $pair=Categories;$parent=$pair[0];$category=$pair[1]
 Edit-Field $category extra /dialog_font 'Segoe UI';Edit-Field $category extra /search_monospace '1' -Choice
 Edit-Field $category extra /selection_single_foreground '1' -Choice
 Edit-Field $category extra /dark_colours/0 '123456'
 Edit-Field $category extra /dark_colours/11 'ABCDEF'
 Invoke-FieldAction $category special /reset_dark_colours
 Cmd $category 1;Cmd $parent 1;$path=Join-Path $verificationRoot 'preferences-extra.json'
 for($i=0;$i -lt 100 -and !(Test-Path $path);$i++){Start-Sleep -Milliseconds 50}
 $stored=Get-Content $path -Raw|ConvertFrom-Json
 if($stored.dialog_font -ne 'Segoe UI' -or !$stored.search_monospace -or !$stored.selection_single_foreground){throw 'Apply did not persist typed settings'}
 if($stored.dark_colours[0] -ne 0x202020 -or $stored.dark_colours[11] -ne 0x484848){throw 'Reset action did not restore the custom dark palette'}
 $editor=[PrefGui]::Editor($main);if($editor -eq [IntPtr]::Zero){throw 'No visible native editor'}
 if((Sci $editor 2756 10) -ne 1){throw 'Selected-text foreground preference did not reach native editor'}
 Reset-Editor $editor
 [void](Sci $editor 0x102 97);$before=Sci $editor 2006
 [void](Sci $editor 0x102 11);if((Sci $editor 2006) -ne $before){throw 'Prevent C0 input did not block vertical-tab WM_CHAR'}
 [void](Sci $editor 0x100 13);[void](Sci $editor 0x101 13);$afterEnter=Sci $editor 2006
 if($afterEnter -le $before){throw 'Prevent C0 input blocked standard Enter'}
 [void](Sci $editor 0x100 9);[void](Sci $editor 0x101 9);$afterTab=Sci $editor 2006
 if($afterTab -le $afterEnter){throw 'Prevent C0 input blocked standard Tab'}
 [void](Sci $editor 0x100 8);[void](Sci $editor 0x101 8)
 if((Sci $editor 2006) -ge $afterTab){throw 'Prevent C0 input blocked standard Backspace'}
 Reset-Editor $editor
 # Simulate settings from a newer version before opening the next transaction.
 $future=Get-Content $path -Raw|ConvertFrom-Json -AsHashtable
 $future['future_native']=@{token='保留🙂'};$future.print['future_spacing']=17
 [IO.File]::WriteAllText($path,($future|ConvertTo-Json -Depth 12))
 $pair=Categories;$parent=$pair[0];$category=$pair[1]
 Edit-Field $category extra /prevent_control_input '0' -Choice
 Edit-Field $category extra /selection_single_foreground '0' -Choice
 Cmd $category 1;Cmd $parent 1
 $future=Get-Content $path -Raw|ConvertFrom-Json
 if($future.future_native.token -ne '保留🙂' -or $future.print.future_spacing -ne 17){throw 'Typed Preferences save lost fields written by a newer version'}
 if((Sci $editor 2756 10) -ne 0){throw 'Disabling selected foreground did not reset the native element'}
 # Start an independent key sequence; a previous handled Backspace leaves
 # Scintilla lastKeyDownConsumed true until another keydown arrives.
 [void](Sci $editor 0x100 0x87);[void](Sci $editor 0x101 0x87)
 [void](Sci $editor 0x102 11)
 if((Sci $editor 2006) -ne 1 -or (Sci $editor 2007 0) -ne 11){throw 'Disabling C0 prevention did not permit the requested control character'}
 Reset-Editor $editor
 foreach($character in '(abc def)'.ToCharArray()){[void](Sci $editor 0x102 ([int]$character))}
 if((Sci $editor 2006) -ne 9){throw 'Scratch delimiter fixture did not enter exactly nine bytes'}
 $x=Sci $editor 2164 0 2;$y=Sci $editor 2165 0 2
 [void](Sci $editor 0x203 8 (($x -band 0xffff) -bor (($y -band 0xffff) -shl 16)))
 if((Sci $editor 2143) -ne 1 -or (Sci $editor 2145) -ne 8){throw "Ctrl-double-click did not select inside configured delimiters: x=$x y=$y position=$(Sci $editor 2023 $x $y) selection=$(Sci $editor 2143)..$(Sci $editor 2145) length=$(Sci $editor 2006)"}
 [void](Sci $editor 2160 9 9)
 [PrefGui]::CtrlDoubleClick($main,$editor,[int]$x,[int]($y+(Sci $editor 2279 0)/2))
 if((Sci $editor 2143) -ne 1 -or (Sci $editor 2145) -ne 8){throw "Real Ctrl-double-click did not select the entire delimiter contents: $(Sci $editor 2143)..$(Sci $editor 2145)"}
 Reset-Editor $editor
 Cmd $main 310;$find=Wait-Dialog 500;$face=[PrefGui]::FontFace([PrefGui]::GetDlgItem($find,500))
 if($face -ne 'Consolas'){throw "Find monospace font not applied: $face"};Cmd $find 2
 # The explicit action applies the draft before opening the separate Style dialog.
 $pair=Categories;$parent=$pair[0];$category=$pair[1]
 Edit-Field $category extra /dialog_font_size '11'
 Edit-Field $category extra /search_monospace '0' -Choice
 Invoke-FieldAction $category special /open_style_configurator
 $style=Wait-Dialog 1102
 if((Get-Content $path -Raw|ConvertFrom-Json).dialog_font_size -ne 11){throw 'Apply-and-open Style action did not commit the Preferences draft'}
 Cmd $style 2
 Cmd $main 310;$find=Wait-Dialog 500;$regularFace=[PrefGui]::FontFace([PrefGui]::GetDlgItem($find,500))
 if($regularFace -ne 'Segoe UI'){throw "Disabling Find monospace did not restore configured dialog font: $regularFace"};Cmd $find 2
 # Alternate modal workflows repeatedly on a real nonempty undoable buffer.
 foreach($character in 'keep undo'.ToCharArray()){[void](Sci $editor 0x102 ([int]$character))}
 $beforeHops=Editor-Snapshot $editor;if((Sci $editor 2174) -ne 1){throw 'Hop fixture must begin with a nonempty undo history'}
 Cmd $main 46001;$style=Wait-Dialog 1102
 for($hop=0;$hop -lt 4;$hop++){
  Select-GlobalOverride $style;Cmd $style 1130
  $parent=Wait-Dialog 1251;Cmd $parent 1251;$category=Wait-Dialog 1450
  Invoke-FieldAction $category special /open_style_configurator;$style=Wait-Dialog 1102
  if((Editor-Snapshot $editor) -ne $beforeHops){throw "Style/Preferences hop $hop changed document bytes, identity or undo history"}
 }
 Cmd $style 2
 if((Editor-Snapshot $editor) -ne $beforeHops){throw 'Closing the final workflow changed document or undo state'}
 Reset-Editor $editor
 [void][PrefGui]::PostMessageW($main,0x10,[IntPtr]::Zero,[IntPtr]::Zero)
 if(!$process.WaitForExit(5000)){throw 'Apply process did not close cleanly before restart'}
 $process=Start-Process -FilePath $Exe -ArgumentList @('--multi-instance','--no-session','--profile',('"'+$verificationRoot+'"')) -WindowStyle Hidden -PassThru
 $main=Wait-Dialog 0
 $pair=Categories;$parent=$pair[0];$category=$pair[1]
 Set-Category $category 0
 if((Value-Text $category 4) -notmatch 'Segoe UI'){throw 'Restart did not load persisted dialog font'}
 Edit-Field $category extra /dialog_font 'Arial';Cmd $category 1
 $original=[IO.File]::ReadAllBytes($path);Move-Item -LiteralPath $path -Destination ($path+'.original');[IO.File]::WriteAllBytes($path,$original)
 Cmd $parent 1;Start-Sleep -Milliseconds 200
 if([Text.Encoding]::UTF8.GetString([IO.File]::ReadAllBytes($path)) -ne [Text.Encoding]::UTF8.GetString($original)){throw 'Concurrent equal-byte identity replacement was overwritten'}
 $errorWindow=[IntPtr]::Zero
 for($i=0;$i -lt 100;$i++){$errorWindow=[PrefGui]::Find($process.Id,2);if($errorWindow -ne [IntPtr]::Zero -and $errorWindow -ne $main){break};Start-Sleep -Milliseconds 50}
 if($errorWindow -eq [IntPtr]::Zero -or $errorWindow -eq $main){throw 'Expected concurrent-edit error was not displayed'}
 Cmd $errorWindow 2
 for($i=0;$i -lt 100 -and ![PrefGui]::IsWindowEnabled($main);$i++){Start-Sleep -Milliseconds 50}
 if(![PrefGui]::IsWindowEnabled($main)){throw 'Main window remained disabled after expected error'}
 $evidence=@{locale=$Locale;pages=$pageEvidence;parent_cancel=$true;apply_persist=$true;restart_reload=$true;foreign_identity_preserved=$true;palette_reset=$true;selected_foreground=$true;c0_and_standard_keys=$true;delimiter_selection=$true;find_font=$face;find_regular_font=$regularFace;style_action=$true;alternating_style_preferences_hops=4;hop_document_undo_unchanged=$true;unknown_fields_preserved=$true;profile=$verificationRoot}
}catch{$scenarioFailure=$_}finally{
 if($process -and !$process.HasExited){
  # Every fixture starts an isolated empty --no-session profile. Discard only
  # its synthetic editor input, and cancel only this process's owned dialogs.
  for($i=0;$i -lt 8;$i++){$dialog=[PrefGui]::Find($process.Id,2);if($dialog -eq [IntPtr]::Zero){break};Cmd $dialog 2}
  $scratch=[PrefGui]::Editor($main);if($scratch -ne [IntPtr]::Zero){Reset-Editor $scratch}
  [void][PrefGui]::PostMessageW($main,0x10,[IntPtr]::Zero,[IntPtr]::Zero)
  if(!$process.WaitForExit(5000)){throw "Owned Preferences process did not close cleanly (pid $($process.Id)); original scenario failure: $scenarioFailure"}
 }
}
if($scenarioFailure){throw $scenarioFailure}
$evidence.clean_exit=$true
$evidence|ConvertTo-Json -Depth 5|Set-Content (Join-Path $verificationRoot 'evidence.json') -Encoding utf8
Write-Output ('Preferences GUI evidence: '+(Join-Path $verificationRoot 'evidence.json'))
