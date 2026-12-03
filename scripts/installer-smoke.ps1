param(
    [string]$Installer='artifacts\WinDrop-Setup-x64.exe',
    [string]$ExpectedAppSha256,
    [string]$ExpectedDiagnosticSha256,
    [switch]$IsolatedCandidate,
    [switch]$ProductionLarge
)
$ErrorActionPreference='Stop'
$workspace=(Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$target=[IO.Path]::GetFullPath((Join-Path $workspace ('artifacts\install-smoke-'+[Guid]::NewGuid().ToString('N'))))
if(!$target.StartsWith($workspace+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase)){throw 'Unsafe installation target'}
$product=if($IsolatedCandidate){'WinDrop Packaging Validation'}else{'WinDrop'}
$registry="Software\Microsoft\Windows\CurrentVersion\Uninstall\$product"
foreach($hive in @([Microsoft.Win32.Registry]::CurrentUser,[Microsoft.Win32.Registry]::LocalMachine)){
    $key=$hive.OpenSubKey($registry)
    if($key){$key.Dispose();throw 'Existing registered installation; use an isolated Windows account/VM'}
}
$shortcuts=@((Join-Path ([Environment]::GetFolderPath('Desktop')) "$product.lnk"),(Join-Path ([Environment]::GetFolderPath('Programs')) "$product.lnk"))
foreach($file in $shortcuts){if(Test-Path -LiteralPath $file){throw 'Existing shortcut; refusing to replace it'}}
$data=Join-Path ([Environment]::GetFolderPath('ApplicationData')) 'org.windrop.desktop'
$baseline=@{}
foreach($name in @('direct-settings.json','direct-history.json','direct-receipts.json')){
    $path=Join-Path $data $name
    if(Test-Path -LiteralPath $path){$baseline[$path]=(Get-FileHash -LiteralPath $path).Hash}
}
$sentinel=Join-Path $workspace ('artifacts\received-preservation-'+[Guid]::NewGuid().ToString('N')+'.wav')
[IO.File]::WriteAllBytes($sentinel,[Text.Encoding]::UTF8.GetBytes('Installer smoke test-owned original'))
$sentinelHash=(Get-FileHash -LiteralPath $sentinel).Hash
$installerPath=(Resolve-Path -LiteralPath (Join-Path $workspace $Installer)).Path
if((Get-Item -LiteralPath $installerPath).VersionInfo.ProductName -ne $product){throw 'Installer product does not match the test isolation mode'}
$install=Start-Process -FilePath $installerPath -WindowStyle Hidden -ArgumentList @('/S',"/D=$target") -PassThru
if(!$install.WaitForExit(60000) -or $install.ExitCode -ne 0){throw 'NSIS install failed or timed out'}
$resources=@('windrop.exe','uninstall.exe','THIRD_PARTY_NOTICES.md','THIRD_PARTY_LICENSES.txt','DEPENDENCIES.json','LICENSE')
foreach($name in $resources){if(!(Test-Path -LiteralPath (Join-Path $target $name))){throw "Missing installed resource: $name"}}
$appPath=Join-Path $target 'windrop.exe'
if($ExpectedAppSha256 -and (Get-FileHash -LiteralPath $appPath).Hash -ne $ExpectedAppSha256){throw 'Installed executable hash differs from the verified application'}
if($ExpectedDiagnosticSha256 -and (Get-FileHash -LiteralPath (Join-Path $target 'windrop-diag.exe')).Hash -ne $ExpectedDiagnosticSha256){throw 'Installed diagnostic executable hash differs from the reviewed build'}
$key=[Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($registry)
if(!$key){throw 'Uninstall registration missing'}
try{$version=$key.GetValue('DisplayVersion')}finally{$key.Dispose()}
if(@($shortcuts | Where-Object {Test-Path -LiteralPath $_}).Count -ne 2){throw 'Expected two installed shortcuts'}
$savedEnv=@{}
foreach($name in @('WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS','WEBVIEW2_USER_DATA_FOLDER','WINDROP_CDP_PORT','WINDROP_SMOKE_REPORT')){$savedEnv[$name]=[Environment]::GetEnvironmentVariable($name,'Process')}
$app=$null
try {
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--remote-debugging-port=9226 --remote-debugging-address=127.0.0.1'
    $env:WEBVIEW2_USER_DATA_FOLDER=Join-Path $target 'test-webview-profile'
    $env:WINDROP_CDP_PORT='9226'
    $env:WINDROP_SMOKE_REPORT=Join-Path $workspace 'artifacts\installed-smoke.json'
    $app=Start-Process -FilePath $appPath -ArgumentList '--isolated-validation' -WindowStyle Hidden -PassThru -RedirectStandardError (Join-Path $workspace 'artifacts\installed-app.stderr.log')
    $ready=$false
    $timer=[Diagnostics.Stopwatch]::StartNew()
    while($timer.Elapsed.TotalSeconds -lt 45){
        if($app.HasExited){Get-Content (Join-Path $workspace 'artifacts\installed-app.stderr.log') -ErrorAction SilentlyContinue;throw "Installed application exited: $($app.ExitCode)"}
        try{$pages=Invoke-RestMethod http://127.0.0.1:9226/json/list -TimeoutSec 2;if($pages | Where-Object url -eq 'http://tauri.localhost/'){$ready=$true;break}}catch{}
        Start-Sleep -Milliseconds 200
    }
    if(!$ready){
        Get-Content (Join-Path $workspace 'artifacts\installed-app.stderr.log') -ErrorAction SilentlyContinue
        $app.Refresh()
        $diagnostics=@{appPid=$app.Id;hasExited=$app.HasExited;windowTitle=$app.MainWindowTitle;windowHandle=$app.MainWindowHandle.ToInt64();interactive=[Environment]::UserInteractive;sessionId=$app.SessionId;webviewProcesses=@(Get-Process msedgewebview2 -ErrorAction SilentlyContinue | Select-Object Id,SessionId,MainWindowTitle);runtimeFiles=@(Get-ChildItem "${env:ProgramFiles(x86)}\Microsoft\EdgeWebView\Application\*\msedgewebview2.exe","$env:LOCALAPPDATA\Microsoft\EdgeWebView\Application\*\msedgewebview2.exe" -ErrorAction SilentlyContinue | ForEach-Object {$_.VersionInfo.FileVersion})}
        $diagnostics | ConvertTo-Json -Depth 5 | Set-Content artifacts/installed-startup-diagnostics.json -Encoding utf8
        $diagnostics | ConvertTo-Json -Depth 5
        Get-NetTCPConnection -LocalPort 9226 -State Listen -ErrorAction SilentlyContinue | Select-Object LocalAddress,LocalPort,OwningProcess | ConvertTo-Json
        node -e "fetch('http://127.0.0.1:9226/json/list',{signal:AbortSignal.timeout(2000)}).then(r=>r.json()).then(p=>console.log(JSON.stringify(p.map(p=>({type:p.type,url:p.url}))))).catch(e=>console.log(JSON.stringify({error:String(e)})))"
        Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | ForEach-Object {[pscustomobject]@{pid=$_.ProcessId;debugPort=([regex]::Match($_.CommandLine,'--remote-debugging-port=\d+')).Value}} | ConvertTo-Json
        throw 'Installed WebView did not become ready within 45 seconds'
    }
    Push-Location $workspace
    try {node scripts/release-smoke.mjs;if($LASTEXITCODE -ne 0){throw 'Installed app smoke failed'}} finally {Pop-Location}
} finally {
    if($app -and !$app.HasExited){[void]$app.CloseMainWindow();if(!$app.WaitForExit(10000)){throw 'Test-owned app did not close; inspect before uninstalling'}}
    foreach($name in $savedEnv.Keys){[Environment]::SetEnvironmentVariable($name,$savedEnv[$name],'Process')}
}
try {
    if($ProductionLarge){ & (Join-Path $PSScriptRoot 'validate-production.ps1') -Large -Executable $appPath }
} finally {
    $uninstall=Start-Process -FilePath (Join-Path $target 'uninstall.exe') -WindowStyle Hidden -ArgumentList @('/S',"_?=$target") -PassThru
    if(!$uninstall.WaitForExit(60000) -or $uninstall.ExitCode -ne 0){throw 'NSIS uninstall failed or timed out'}
}
foreach($path in $baseline.Keys){if(!(Test-Path -LiteralPath $path) -or (Get-FileHash -LiteralPath $path).Hash -ne $baseline[$path]){throw 'Personal settings/history changed'}}
if((Get-FileHash -LiteralPath $sentinel).Hash -ne $sentinelHash){throw 'Personal file changed'}
if(Test-Path -LiteralPath (Join-Path $target 'windrop.exe')){throw 'Installed executable remains'}
$key=[Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($registry)
if($key){$key.Dispose();throw 'Uninstall registration remains'}
foreach($file in $shortcuts){if(Test-Path -LiteralPath $file){throw 'Test installation shortcut remains'}}
$result=@{passed=$true;version=$version;installerSha256=(Get-FileHash -LiteralPath $installerPath).Hash;resources=$resources.Count;shortcuts=2;installedStartup=$true;embeddedWeb=$true;uninstalled=$true;preservedPreferenceFiles=$baseline.Count;receivedFilePreserved=$true;interactiveWizardTested=$false;freshWebViewBootstrapTested=$false;target=$target}
$result | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $workspace 'artifacts\installation-validation.json') -Encoding utf8
$result | ConvertTo-Json
