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
    $messages=& cargo test @flags --bin suiteprint --no-run --message-format=json-render-diagnostics
    if($LASTEXITCODE){throw 'Test build failed'}
    $runner=$messages | ForEach-Object { $_ | ConvertFrom-Json } | Where-Object { $_.reason -eq 'compiler-artifact' -and $_.target.name -eq 'suiteprint' -and $_.executable } | Select-Object -Last 1 -ExpandProperty executable
    if(!$runner){throw 'Test executable not found'}
    # The two slow tests run next to the others. render_ui stays with the rest: it reads a file written by editor_roundtrip.
    $slow='tests::transitions_settle','tests::transitions_settle_editor'
    $groups=@("--exact $($slow[0])","--exact $($slow[1])","--exact --skip $($slow[0]) --skip $($slow[1]) --test-threads=1")
    New-Item -ItemType Directory -Path 'target\qa' -Force | Out-Null
    $jobs=for($i=0;$i -lt $groups.Count;$i++){
        $log="$PWD\target\qa\tests-$i.log"
        $process=Start-Process -FilePath $runner -ArgumentList $groups[$i] -NoNewWindow -PassThru -RedirectStandardOutput $log -RedirectStandardError "$log.err"
        $null=$process.Handle # Keeps ExitCode available in PowerShell 5.1
        [pscustomobject]@{Process=$process;Log=$log}
    }
    $passed=0; $failed=$false
    foreach($job in $jobs){
        $job.Process.WaitForExit()
        $text=[IO.File]::ReadAllText($job.Log)
        if($job.Process.ExitCode -ne 0){ $failed=$true; Write-Host $text; Write-Host ([IO.File]::ReadAllText("$($job.Log).err")) }
        if($text -match '(\d+) passed'){ $passed+=[int]$Matches[1] }
    }
    if($failed){throw 'Tests failed'}
    $expected=@(& $runner --list | Where-Object { $_ -match ': test$' }).Count - @(& $runner --list --ignored | Where-Object { $_ -match ': test$' }).Count
    if($passed -ne $expected){throw "Only $passed of $expected tests ran"}
    Write-Host "$passed tests passed"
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
