param([switch]$Large,[switch]$BatchesOnly,[string]$Executable)
$ErrorActionPreference='Stop'
$workspace=(Resolve-Path (Join-Path $PSScriptRoot '..')).Path
if(!$Executable){$Executable=Join-Path $workspace 'src-tauri\target\release\windrop.exe'}
$executable=(Resolve-Path -LiteralPath $Executable).Path
if(Get-Process windrop -ErrorAction SilentlyContinue){throw 'A WinDrop process is already running; leave it untouched'}
$edge=Join-Path ${env:ProgramFiles(x86)} 'Microsoft\Edge\Application\msedge.exe'
if(!(Test-Path -LiteralPath $edge)){throw 'Edge is required for the real browser suite'}
$session=Join-Path $workspace ('artifacts\production-validation-'+[Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $session | Out-Null
$names=@('WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS','WEBVIEW2_USER_DATA_FOLDER','WINDROP_CDP_PORT','WINDROP_APP_ORIGIN','WINDROP_LAN_IP')
$saved=@{};foreach($name in $names){$saved[$name]=[Environment]::GetEnvironmentVariable($name,'Process')}
$app=$null;$browser=$null
Push-Location $workspace
try {
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--remote-debugging-port=9225 --remote-debugging-address=127.0.0.1'
    $env:WEBVIEW2_USER_DATA_FOLDER=Join-Path $session 'webview'
    $env:WINDROP_CDP_PORT='9225'
    $env:WINDROP_APP_ORIGIN='http://tauri.localhost/'
    $env:WINDROP_LAN_IP='127.0.0.1'
    $app=Start-Process -FilePath $executable -ArgumentList '--isolated-validation' -WindowStyle Hidden -PassThru -RedirectStandardOutput (Join-Path $session 'app.stdout.log') -RedirectStandardError (Join-Path $session 'app.stderr.log')
    $browserArgs=@('--headless=new','--disable-gpu','--no-first-run','--no-default-browser-check','--remote-debugging-port=9224','--remote-debugging-address=127.0.0.1',('--user-data-dir="'+(Join-Path $session 'edge')+'"'),'about:blank')
    $browser=Start-Process -FilePath $edge -WindowStyle Hidden -ArgumentList $browserArgs -PassThru
    foreach($port in @(9225,9224)){
        $ready=$false
        $timer=[Diagnostics.Stopwatch]::StartNew()
        while($timer.Elapsed.TotalSeconds -lt 45){
            if($app.HasExited){Get-Content (Join-Path $session 'app.stderr.log') -ErrorAction SilentlyContinue;throw "Owned application exited before CDP startup: $($app.ExitCode)"}
            try{$pages=Invoke-RestMethod "http://127.0.0.1:$port/json/list" -TimeoutSec 2;if($pages){$ready=$true;break}}catch{}
            Start-Sleep -Milliseconds 200
        }
        if(!$ready){Get-Content (Join-Path $session 'app.stderr.log') -ErrorAction SilentlyContinue;throw "CDP test endpoint $port did not start within 45 seconds"}
    }
    if($BatchesOnly){
        node scripts/browser-batch-integration.mjs
        if($LASTEXITCODE -ne 0){throw 'Real browser batch suite failed'}
        @{passed=$true;session=$session;executable=$executable;executableSha256=(Get-FileHash -LiteralPath $executable).Hash;physicalSafariTested=$false} | ConvertTo-Json | Set-Content artifacts/installed-batch-validation.json -Encoding utf8
        return
    }
    node scripts/release-smoke.mjs
    if($LASTEXITCODE -ne 0){throw 'Release smoke failed'}
    node scripts/ui-integration.mjs
    if($LASTEXITCODE -ne 0){throw 'Real UI suite failed'}
    if($Large){node scripts/direct-integration.mjs --browser --large}else{node scripts/direct-integration.mjs --browser}
    if($LASTEXITCODE -ne 0){throw 'Real transfer suite failed'}
    # Give the batch suite its own browser process/profile. Reusing an audio/download
    # tab can leave Edge's renderer unresponsive during the next navigation.
    if($browser -and !$browser.HasExited){Stop-Process -Id $browser.Id;[void]$browser.WaitForExit(5000)}
    $browserArgs=@('--headless=new','--disable-gpu','--no-first-run','--no-default-browser-check','--remote-debugging-port=9224','--remote-debugging-address=127.0.0.1',('--user-data-dir="'+(Join-Path $session 'edge-batches')+'"'),'about:blank')
    $browser=Start-Process -FilePath $edge -WindowStyle Hidden -ArgumentList $browserArgs -PassThru
    $ready=$false
    $timer=[Diagnostics.Stopwatch]::StartNew()
    while($timer.Elapsed.TotalSeconds -lt 45){
        try{$pages=Invoke-RestMethod http://127.0.0.1:9224/json/list -TimeoutSec 2;if($pages | Where-Object url -eq 'about:blank'){$ready=$true;break}}catch{}
        Start-Sleep -Milliseconds 200
    }
    if(!$ready){throw 'Fresh batch test browser did not start'}
    node scripts/browser-batch-integration.mjs
    if($LASTEXITCODE -ne 0){throw 'Real browser batch suite failed'}
    node scripts/capture-screenshots.mjs
    if($LASTEXITCODE -ne 0){throw 'Real screenshot capture failed'}
    $app.Refresh()
    @{passed=$true;session=$session;executable=$executable;executableSha256=(Get-FileHash -LiteralPath $executable).Hash;largeRequested=[bool]$Large;physicalSafariTested=$false;peakRustWorkingSetBytes=$app.PeakWorkingSet64} | ConvertTo-Json | Set-Content artifacts/production-validation.json -Encoding utf8
    Write-Output 'Production WebView2, UI, QR, real transfers and browser batches passed.'
} finally {
    if($app -and !$app.HasExited){[void]$app.CloseMainWindow();if(!$app.WaitForExit(10000)){Write-Warning 'Owned test WinDrop remains running; inspect before rerun'}}
    if($browser -and !$browser.HasExited){Stop-Process -Id $browser.Id}
    foreach($name in $names){[Environment]::SetEnvironmentVariable($name,$saved[$name],'Process')}
    Pop-Location
}
