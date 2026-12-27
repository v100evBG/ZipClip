# Builds ZipClip Setup and the ZipClip package, signs both and puts them in release\.
# With -Publish it also creates the release on GitHub. Push your commits first.
param([switch]$Publish, [string]$Key = "$HOME\.zipclip\update.key")
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$root = Split-Path $PSScriptRoot
$repo = 'v100evBG/ZipClip'
Set-Location $root

function Get-Version($file) { [regex]::Match([IO.File]::ReadAllText("$root\$file"), '(?m)^version = "([^"]+)"').Groups[1].Value }
function Confirm-Ok($what) { if ($LASTEXITCODE) { throw "$what failed." } }

$version = Get-Version 'src-tauri\Cargo.toml'
if ($version -ne (Get-Version 'installer\Cargo.toml')) { throw 'src-tauri\Cargo.toml and installer\Cargo.toml must have the same version.' }
# What is new in this version, from the list the app itself shows.
$entry = [regex]::Match([IO.File]::ReadAllText("$root\src\lib\changelog.ts"), "(?s)version: `"$([regex]::Escape($version))`",\s*en: \[(.*?)\],\s*bg:")
$added = [regex]::Matches($entry.Groups[1].Value, '"((?:[^"\\]|\\.)*)"') | ForEach-Object { "- $($_.Groups[1].Value)" }
if (-not $added) { throw "src\lib\changelog.ts has nothing for $version." }
if (-not (Test-Path $Key)) { throw "The signing key is not at $Key. Installed copies only accept updates signed with it." }
if (-not (Test-Path 'src-tauri\resources\ffmpeg\ffmpeg.exe')) { throw 'Run scripts\get-ffmpeg.ps1 first.' }
if ($Publish) {
    if (git status --porcelain) { throw 'Commit your changes first.' }
    git fetch -q origin; Confirm-Ok 'git fetch'
    if ((git rev-parse HEAD) -ne (git rev-parse origin/main)) { throw 'Push your commits first.' }
    # The sign-in that git already uses for GitHub. PowerShell may put an invisible mark in front of piped text, which git refuses.
    $plain = New-Object Text.UTF8Encoding $false
    [Console]::InputEncoding = $plain
    $OutputEncoding = $plain
    $login = "protocol=https`nhost=github.com`n`n" | git credential fill
    $token = ($login | Where-Object { $_ -like 'password=*' }) -replace '^password=', ''
    if (-not $token) { throw 'Git has no sign-in for GitHub on this PC.' }
}

$out = "$root\release"
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory $out | Out-Null
$env:CARGO_TARGET_DIR = $null

# Built from its own folder, because its .cargo\config.toml only counts there.
Push-Location installer
cargo build --release; Confirm-Ok 'Building the installer'
Pop-Location
Copy-Item 'installer\target\release\ZipClip-Setup.exe' 'src-tauri\resources\setup\' -Force
Copy-Item 'installer\target\release\ZipClip-Setup.exe' $out

pnpm tauri build; Confirm-Ok 'Building ZipClip'
Copy-Item "src-tauri\target\release\bundle\nsis\ZipClip_${version}_x64-setup.exe" "$out\ZipClip_${version}_x64.exe"

# What the installed app is made of. Updates compare it with what is on the PC and only download the packed files that changed.
# FFmpeg isn't packed on its own: it hardly ever changes, and when it does the full package is used.
function Compress-File($from, $to) {
    $in = [IO.File]::OpenRead($from); $file = [IO.File]::Create($to)
    $gz = New-Object IO.Compression.GZipStream $file, ([IO.Compression.CompressionLevel]::Optimal)
    $in.CopyTo($gz); $gz.Dispose(); $file.Dispose(); $in.Dispose()
}
$parts = @([pscustomobject]@{ path = 'zipclip.exe'; from = "$root\src-tauri\target\release\zipclip.exe" })
foreach ($folder in 'ffmpeg', 'setup') {
    Get-ChildItem "src-tauri\resources\$folder" -File | Where-Object Name -ne '.gitkeep' | ForEach-Object { $parts += [pscustomobject]@{ path = "$folder/$($_.Name)"; from = $_.FullName } }
}
$list = foreach ($part in $parts) {
    $asset = $null
    if ($part.path -notlike 'ffmpeg/*') {
        $asset = "$(Split-Path $part.path -Leaf).gz"
        Compress-File $part.from "$out\$asset"
    }
    [ordered]@{ path = $part.path; sha256 = (Get-FileHash $part.from).Hash.ToLower(); size = (Get-Item $part.from).Length; asset = $asset }
}
[IO.File]::WriteAllText("$out\ZipClip_${version}_files.json", (@{ files = @($list) } | ConvertTo-Json -Depth 4))

foreach ($file in Get-ChildItem $out | Where-Object Extension -in '.exe', '.json') {
    pnpm tauri signer sign --private-key-path $Key --password '""' --app-version $version $file.FullName | Out-Null; Confirm-Ok 'Signing'
    $sig = "$($file.FullName).sig"
    [IO.File]::WriteAllBytes("$($file.FullName).minisig", [Convert]::FromBase64String([IO.File]::ReadAllText($sig).Trim()))
    Remove-Item $sig
}
Get-ChildItem $out | Format-Table Name, Length
if (-not $Publish) { return }

$headers = @{ Authorization = "Bearer $token"; Accept = 'application/vnd.github+json'; 'User-Agent' = 'ZipClip-release' }
$api = "https://api.github.com/repos/$repo/releases"
$notes = "## New in $version`n`n$($added -join "`n")`n`n## Install`n`nDownload **ZipClip-Setup.exe** and open it. It gets the newest version and installs it.`n`nWindows may warn about an unknown publisher. Press **More info**, then **Run anyway**."
$body = @{ tag_name = "v$version"; target_commitish = (git rev-parse HEAD); name = "ZipClip $version"; body = $notes; draft = $true } | ConvertTo-Json
$release = Invoke-RestMethod $api -Method Post -Headers $headers -Body $body -ContentType 'application/json'
# It stays a draft until every file is there, so nobody gets half a release.
foreach ($file in Get-ChildItem $out) {
    Write-Host "Uploading $($file.Name)"
    Invoke-RestMethod "https://uploads.github.com/repos/$repo/releases/$($release.id)/assets?name=$($file.Name)" -Method Post -Headers $headers -InFile $file.FullName -ContentType 'application/octet-stream' -TimeoutSec 1800 | Out-Null
}
$done = Invoke-RestMethod "$api/$($release.id)" -Method Patch -Headers $headers -Body '{"draft":false}' -ContentType 'application/json'
git fetch -q --tags origin
Write-Host "Published: $($done.html_url)"
