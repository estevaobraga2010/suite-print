$ErrorActionPreference='Stop'
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try{
    $id=[guid]::NewGuid().ToString('N')
    $key='Software\Microsoft\Windows\CurrentVersion\Uninstall\EstevaoBraga.SuitePrint'
    $code=[IO.File]::ReadAllText("$PWD\setup\Setup.cs")
    if(!$code.Contains($key)){throw 'Setup registry key not found'}
    $testCode=$code.Replace($key,"Software\SuitePrintTests\$id").Replace('ScreenShotGlass.Open.6FD09C43',"SuitePrint.Test.$id")
    New-Item -ItemType Directory -Path target\qa -Force | Out-Null
    $resources='Suite Print.exe,SuitePrintApp','target\ffmpeg.gz,Encoder','Media\LICENSE.txt,EncoderLicense','Media\FFmpeg.txt,EncoderNotice','target\RemoveSuitePrint.exe,RemoveApp'
    # Each runs with its own registry key, so they can run at the same time.
    $jobs=foreach($test in @('InstallerTest',$id,'Installer'),@('WizardTest','pages','Wizard'),@('WizardTest','moving','Wizard')){
        $own="$($test[0])-$($test[1].Substring(0,5))"
        [IO.File]::WriteAllText("$PWD\target\qa\$own.cs",$testCode.Replace($id,"$id-$own"),[Text.Encoding]::UTF8)
        & .\setup\Compile.ps1 -Out "target\qa\$own.exe" -Sources "target\qa\$own.cs",'setup\Window.cs','setup\Look.cs',"tests\$($test[2]).cs" -Resources $resources -Main $test[0] -Target exe | Out-Host
        $argument=if($test[0] -eq 'InstallerTest'){"$id-$own"}else{$test[1]}
        $process=Start-Process -FilePath "$PWD\target\qa\$own.exe" -ArgumentList $argument -NoNewWindow -PassThru -RedirectStandardOutput "target\qa\$own.log" -RedirectStandardError "target\qa\$own.log.err"
        $null=$process.Handle # Keeps ExitCode available in PowerShell 5.1
        [pscustomobject]@{Process=$process;Log="$PWD\target\qa\$own.log"}
    }
    $failed=$false
    foreach($job in $jobs){
        $job.Process.WaitForExit()
        Write-Host ([IO.File]::ReadAllText($job.Log)+[IO.File]::ReadAllText("$($job.Log).err"))
        if($job.Process.ExitCode){$failed=$true}
    }
    if($failed){throw 'installer test'}
} finally{Pop-Location}
