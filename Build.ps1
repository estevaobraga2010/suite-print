param([switch]$Offline)
$ErrorActionPreference='Stop'
Push-Location -LiteralPath $PSScriptRoot
$originalPath=$env:PATH
$originalCargo=$env:CARGO_HOME
$originalRust=$env:RUSTUP_HOME
try {
    $tools=Join-Path $env:LOCALAPPDATA 'SuitePrintDev'
    if(Test-Path -LiteralPath "$tools\cargo\bin\cargo.exe"){
        $env:CARGO_HOME=Join-Path $tools 'cargo'
        $env:RUSTUP_HOME=Join-Path $tools 'rustup'
        $env:PATH="$tools\cargo\bin;$env:PATH"
    }
    $flags=@('--locked')
    if($Offline){ $flags+='--offline' }
    & cargo test @flags --bin suiteprint -- --test-threads=1
    if($LASTEXITCODE){throw 'Tests failed'}
    & cargo build @flags --release
    if($LASTEXITCODE){throw 'Rust build failed'}
    & .\target\release\package.exe
    if($LASTEXITCODE){throw 'Resource packaging failed'}
    $csc=Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
    New-Item -ItemType Directory -Path 'Instalador' -Force | Out-Null
    if(!(Test-Path 'target\ffmpeg.gz') -or (Get-Item 'target\ffmpeg.gz').LastWriteTimeUtc -lt (Get-Item 'Media\ffmpeg.exe').LastWriteTimeUtc){
        $inputFile=[IO.File]::OpenRead("$PWD\Media\ffmpeg.exe")
        try{
            $outputFile=[IO.File]::Create("$PWD\target\ffmpeg.gz.tmp")
            try{
                $gzip=New-Object IO.Compression.GZipStream($outputFile,[IO.Compression.CompressionMode]::Compress)
                try{$inputFile.CopyTo($gzip)}finally{$gzip.Dispose()}
            }finally{$outputFile.Dispose()}
        }finally{$inputFile.Dispose()}
        Move-Item -LiteralPath 'target\ffmpeg.gz.tmp' -Destination 'target\ffmpeg.gz' -Force
    }
    & $csc /nologo /codepage:65001 /target:winexe /optimize+ /win32icon:assets\SuitePrint.ico /out:target\RemoveSuitePrint.exe setup\Setup.cs
    if($LASTEXITCODE){throw 'Uninstaller failed'}
    & $csc /nologo /codepage:65001 /target:winexe /optimize+ /win32icon:assets\SuitePrint.ico '/resource:Suite Print.exe,SuitePrintApp' '/resource:target\ffmpeg.gz,Encoder' '/resource:Media\LICENSE.txt,EncoderLicense' '/resource:Media\FFmpeg.txt,EncoderNotice' '/resource:target\RemoveSuitePrint.exe,RemoveApp' '/out:Instalador\Suite Print Setup.exe' setup\Setup.cs
    if($LASTEXITCODE){throw 'Setup failed'}
    $assembly=[Reflection.Assembly]::Load([IO.File]::ReadAllBytes((Resolve-Path 'Instalador\Suite Print Setup.exe').Path))
    $payload=$assembly.GetManifestResourceStream('SuitePrintApp')
    try {
        if((Get-FileHash -InputStream $payload).Hash -ne (Get-FileHash 'Suite Print.exe').Hash){throw 'Payload mismatch'}
    } finally { $payload.Dispose() }
    Write-Host 'Suite Print 2.1.2 - OK'
} finally {
    $env:PATH=$originalPath
    $env:CARGO_HOME=$originalCargo
    $env:RUSTUP_HOME=$originalRust
    Pop-Location
}
