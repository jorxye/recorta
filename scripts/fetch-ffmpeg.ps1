# Downloads the pinned FFmpeg build that gets embedded in Recorta.exe.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$version = '9.1'
$sha256 = 'b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd'
$url = "https://www.gyan.dev/ffmpeg/builds/packages/ffmpeg-$version-essentials_build.zip"

$root = Split-Path $PSScriptRoot -Parent
$tmp = Join-Path ([IO.Path]::GetTempPath()) "recorta-ffmpeg-$version"
New-Item -ItemType Directory -Force $tmp, (Join-Path $root 'assets') | Out-Null
$zip = Join-Path $tmp 'ffmpeg.zip'
Invoke-WebRequest $url -OutFile $zip -UseBasicParsing
if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne $sha256) { throw 'FFmpeg checksum mismatch' }
Expand-Archive $zip -DestinationPath $tmp -Force
$build = Join-Path $tmp "ffmpeg-$version-essentials_build"
Copy-Item (Join-Path $build 'bin\ffmpeg.exe') (Join-Path $root 'assets\ffmpeg.exe') -Force
Copy-Item (Join-Path $build 'LICENSE') (Join-Path $root 'assets\FFMPEG-LICENSE.txt') -Force
Write-Host "FFmpeg $version ready in assets/"
