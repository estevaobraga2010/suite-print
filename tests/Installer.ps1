$ErrorActionPreference='Stop'
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try{
    $id=[guid]::NewGuid().ToString('N')
    $key='Software\Microsoft\Windows\CurrentVersion\Uninstall\EstevaoBraga.SuitePrint'
    $code=[IO.File]::ReadAllText("$PWD\setup\Setup.cs")
    if(!$code.Contains($key)){throw 'Setup registry key not found'}
    $testCode=$code.Replace($key,"Software\SuitePrintTests\$id").Replace('ScreenShotGlass.Open.6FD09C43',"SuitePrint.Test.$id")
    New-Item -ItemType Directory -Path target\qa -Force | Out-Null
    [IO.File]::WriteAllText("$PWD\target\qa\SetupIsolated.cs",$testCode,[Text.Encoding]::UTF8)
    & "$env:windir\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /codepage:65001 /main:InstallerTest '/resource:Suite Print.exe,SuitePrintApp' '/resource:target\ffmpeg.gz,Encoder' '/resource:Media\LICENSE.txt,EncoderLicense' '/resource:Media\FFmpeg.txt,EncoderNotice' '/resource:target\RemoveSuitePrint.exe,RemoveApp' /out:target\qa\InstallerTest.exe target\qa\SetupIsolated.cs tests\Installer.cs
    if($LASTEXITCODE){throw 'compiler'}
    & .\target\qa\InstallerTest.exe $id
    if($LASTEXITCODE){throw 'installer test'}
} finally{Pop-Location}
