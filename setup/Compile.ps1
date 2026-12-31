# Compiles the installer window (WPF, part of Windows) with the fonts of the app inside.
param([string]$Out,[string[]]$Sources,[string[]]$Resources=@(),[string]$Main='Setup',[string]$Target='winexe')
$ErrorActionPreference='Stop'
$name=[IO.Path]::GetFileNameWithoutExtension($Out)
$pack="target\$name.g.resources"
# WPF finds embedded files only in "<assembly>.g.resources", by lower-case path.
$writer=New-Object Resources.ResourceWriter("$PWD\$pack")
foreach($font in 'WixMadeforDisplay-SemiBold.ttf','WixMadeforDisplay-ExtraBold.ttf'){
    $writer.AddResource("fonts/$($font.ToLower())",(New-Object IO.MemoryStream(,[IO.File]::ReadAllBytes("$PWD\assets\fonts\$font"))))
}
$writer.Close()
$framework=Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319'
$options=@('/nologo','/codepage:65001',"/target:$Target",'/optimize+',"/main:$Main",'/win32icon:assets\SuitePrint.ico',"/lib:$framework\WPF",
    '/r:PresentationFramework.dll','/r:PresentationCore.dll','/r:WindowsBase.dll','/r:System.Xaml.dll',"/resource:$pack,$name.g.resources","/out:$Out")
$options+=$Resources | ForEach-Object { "/resource:$_" }
& "$framework\csc.exe" @options @Sources
if($LASTEXITCODE){throw "Compiler failed: $Out"}
