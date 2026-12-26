# Downloads the FFmpeg build that ships with ZipClip and checks it against the published checksum.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$name = 'ffmpeg-n8.1-latest-win64-gpl-shared-8.1'
$base = 'https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/latest'
$target = Join-Path $PSScriptRoot '..\src-tauri\resources\ffmpeg'
$temp = Join-Path ([IO.Path]::GetTempPath()) "zipclip-ffmpeg-$PID"

New-Item -ItemType Directory -Force $temp, $target | Out-Null
try {
    $zip = Join-Path $temp "$name.zip"
    Write-Host 'Downloading FFmpeg (about 95 MB)...'
    Invoke-WebRequest "$base/$name.zip" -OutFile $zip -UseBasicParsing
    Invoke-WebRequest "$base/checksums.sha256" -OutFile "$temp\sums" -UseBasicParsing

    $line = Get-Content "$temp\sums" | Where-Object { $_ -match "\s\*?$([regex]::Escape($name))\.zip$" }
    if (-not $line) { throw 'No checksum was published for this build.' }
    $expected = ($line -split '\s+')[0]
    if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne $expected) { throw 'The download does not match its checksum.' }

    Expand-Archive $zip $temp
    $root = Join-Path $temp $name
    Copy-Item "$root\bin\ffmpeg.exe", "$root\bin\ffprobe.exe", "$root\bin\*.dll", "$root\LICENSE.txt" $target -Force
    Write-Host "FFmpeg is ready in $((Resolve-Path $target).Path)"
}
finally {
    Remove-Item -Recurse -Force $temp
}
