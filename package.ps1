# Builds the zip people download: ./package.ps1
$ErrorActionPreference = 'Stop'
& "$PSScriptRoot\build.ps1" build --release
if ($LASTEXITCODE) { exit $LASTEXITCODE }
$out = "$PSScriptRoot\target\release"
$version = (Select-String -Path "$PSScriptRoot\Cargo.toml" -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
if ([Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes("$out\deck.exe")).Contains($HOME)) { throw 'deck.exe contains your user folder path' }
& "$PSScriptRoot\licenses\collect.ps1" "$out\THIRD-PARTY.txt"
New-Item -ItemType Directory -Force "$PSScriptRoot\dist" | Out-Null
$zip = "$PSScriptRoot\dist\Deck-$version-windows-x64.zip"
Compress-Archive -Force -Path "$out\deck.exe", "$out\WebView2Loader.dll", "$PSScriptRoot\LICENSE", "$out\THIRD-PARTY.txt" -DestinationPath $zip
Get-FileHash $zip | Format-List Path, Hash
