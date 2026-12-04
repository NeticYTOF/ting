# Installs ratata — ting's download engine — beside ting.exe on Windows.
# Pulls the latest release from the project's own GitHub releases; the
# package carries ffmpeg beside the exe, so downloads work out of the box.
# Best-effort: ting also installs the engine itself on the first fetch.
param([string]$Dest = "")

$ErrorActionPreference = "Stop"
if (-not $Dest) { $Dest = Split-Path -Parent $MyInvocation.MyCommand.Path }

$api = "https://api.github.com/repos/NeticYTOF/ratata/releases"
Write-Host "· looking up the latest ratata release"
$releases = Invoke-RestMethod -Uri $api -Headers @{ "User-Agent" = "ting-install" }

$asset = $null
foreach ($rel in $releases) {
    if ($rel.draft -or $rel.prerelease) { continue }
    foreach ($a in $rel.assets) {
        if ($a.name -match '(?i)windows|win64' -and $a.name -match '(?i)\.zip$') {
            $asset = $a
            break
        }
    }
    if ($asset) { break }
}
if (-not $asset) {
    Write-Host "! no ratata build found for Windows — ting will install it on first fetch"
    exit 0
}

$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("ting-ratata-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $tmp | Out-Null
try {
    $zip = Join-Path $tmp "ratata.zip"
    Write-Host ("· downloading " + $asset.name)
    Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $zip -UseBasicParsing
    $stage = Join-Path $tmp "stage"
    Expand-Archive -Path $zip -DestinationPath $stage -Force

    $exe = Get-ChildItem -Path $stage -Recurse -Filter "ratata.exe" | Select-Object -First 1
    if (-not $exe) {
        Write-Host "! ratata package had no program — ting will install it on first fetch"
        exit 0
    }
    New-Item -ItemType Directory -Path $Dest -Force | Out-Null
    Copy-Item $exe.FullName (Join-Path $Dest "ratata.exe") -Force
    $ff = Get-ChildItem -Path $stage -Recurse -Filter "ffmpeg.exe" | Select-Object -First 1
    if ($ff) { Copy-Item $ff.FullName (Join-Path $Dest "ffmpeg.exe") -Force }
    Write-Host ("· installed ratata into " + $Dest)
}
finally {
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
