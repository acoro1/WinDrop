$ErrorActionPreference='Stop'
$executable=[Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('__SHELL__'))
$source=[Convert]::FromBase64String('__SCRIPT__')

# EncodedCommand uses UTF-16 and expands script size. Keep the approved plan
# in memory and compress it so long paths and existing rules fit on the command line.
$buffer=[IO.MemoryStream]::new()
$gzip=[IO.Compression.GZipStream]::new($buffer,[IO.Compression.CompressionMode]::Compress,$true)
try { $gzip.Write($source,0,$source.Length) } finally { $gzip.Dispose() }
$payload=[Convert]::ToBase64String($buffer.ToArray())
$buffer.Dispose()
$loader=@'
$ErrorActionPreference='Stop'
$buffer=[IO.MemoryStream]::new([Convert]::FromBase64String('__GZIP__'))
$gzip=[IO.Compression.GZipStream]::new($buffer,[IO.Compression.CompressionMode]::Decompress)
$reader=[IO.StreamReader]::new($gzip)
try { & ([ScriptBlock]::Create($reader.ReadToEnd())) } finally { $reader.Dispose() }
'@
$encoded=[Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($loader.Replace('__GZIP__',$payload)))
$process=Start-Process -FilePath $executable -WindowStyle Hidden -Verb RunAs -ArgumentList @('-NoProfile','-NonInteractive','-EncodedCommand',$encoded) -Wait -PassThru
if($process.ExitCode -ne 0){throw 'Windows did not apply the reviewed network permission'}
