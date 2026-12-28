# Writes the notices of everything inside deck.exe and beside it: licenses/collect.ps1 <output file>
# Texts come from the crates and from Rust itself; the .txt files here are for the few that ship without one.
param([Parameter(Mandatory)] [string] $Out)
$ErrorActionPreference = 'Stop'
$toolchain = 'stable-x86_64-pc-windows-gnu'
$texts = [ordered]@{}
function Add-Text([string] $name, [string] $text) {
  $text = ($text -replace "`r", '').Trim("`n", ' ', [char]0xFEFF)
  if (-not $text) { throw "$name has an empty licence text" }
  if (-not $texts.Contains($text)) { $texts[$text] = [Collections.Generic.List[string]]::new() }
  if ($texts[$text] -notcontains $name) { $texts[$text].Add($name) }
}
$plain = { param($html) [Net.WebUtility]::HtmlDecode(($html -replace '<[^>]*>', '')) }

Add-Text 'WebView2Loader.dll (Microsoft Edge WebView2 SDK)' (Get-Content -Raw "$PSScriptRoot\WebView2Loader.dll.txt")
Add-Text 'MinGW-w64 runtime' (Get-Content -Raw "$PSScriptRoot\mingw-w64-runtime.txt")

# What `cargo tree` lists is what goes into the exe; `cargo metadata` knows where each one lives.
$target = 'x86_64-pc-windows-gnu'
$used = cargo tree --manifest-path "$PSScriptRoot\..\Cargo.toml" --locked -e normal --target $target --prefix none -f '{p}'
if ($LASTEXITCODE) { throw 'cargo tree failed' }
$used = $used | ForEach-Object { ($_ -split ' ')[0..1] -join ' ' } | Sort-Object -Unique
$all = cargo metadata --manifest-path "$PSScriptRoot\..\Cargo.toml" --locked --format-version 1 --filter-platform $target | ConvertFrom-Json -AsHashtable
if ($LASTEXITCODE) { throw 'cargo metadata failed' }
$own = @{ 'imap-proto' = 'imap-proto'; 'webview2-com' = 'webview2-com'; 'webview2-com-macros' = 'webview2-com'; 'webview2-com-sys' = 'webview2-com' }
foreach ($p in $all.packages | Sort-Object { $_.name }) {
  if ($p.name -eq 'deck' -or $used -notcontains "$($p.name) v$($p.version)") { continue }
  $files = @(Get-ChildItem (Split-Path $p.manifest_path) | Where-Object Name -Match '^(licen[sc]e|copying|unlicense|notice|copyright)' |
    ForEach-Object { if ($_.PSIsContainer) { Get-ChildItem $_ -File -Recurse } else { $_ } })
  if (-not $files -and $own[$p.name]) { $files = @(Get-Item "$PSScriptRoot\$($own[$p.name]).txt") }
  if (-not $files) { throw "$($p.name) $($p.version) has no licence text. Put the official one in licenses\ and name it here." }
  foreach ($f in $files) { Add-Text "$($p.name) $($p.version)" (Get-Content -Raw $f) }
}

# Rust's own library, and the crates inside it. Its list also names what only Rust's own tests use, so keep to the
# crates that were built for Windows.
$sysroot = rustc "+$toolchain" --print sysroot
$doc = "$sysroot\share\doc\rust"
$built = Get-ChildItem "$sysroot\lib\rustlib\$target\lib\*.rlib" | ForEach-Object { $_.Name -replace '^lib|-[0-9a-f]+\.rlib$', '' }
if (-not $built) { throw 'Rust''s Windows library was not found' }
$html = Get-Content -Raw "$doc\COPYRIGHT-library.html"
$cut = $html.IndexOf('<h2 id="out-of-tree-dependencies">')
if ($cut -lt 0) { throw 'Rust changed the layout of COPYRIGHT-library.html' }
Add-Text 'Rust Standard Library' ((& $plain $html.Substring($html.IndexOf('<h2 id="in-tree-files">'), $cut - $html.IndexOf('<h2 id="in-tree-files">'))) -replace '(?m)^\s+$', '' -replace "\n{2,}", "`n")
foreach ($f in 'MIT', 'Apache-2.0', 'LLVM-exception', 'Unicode-3.0') { Add-Text 'Rust Standard Library' (Get-Content -Raw "$doc\licenses\$f.txt") }
# Left out of Rust's list, though it is built in.
Add-Text 'addr2line (in the Rust Standard Library)' (Get-Content -Raw "$PSScriptRoot\addr2line.txt")
foreach ($part in $html.Substring($cut) -split '<h3>' | Select-Object -Skip 1) {
  $name = (& $plain ($part -split '</h3>')[0]) -replace '^[^\w]+', ''
  if ($built -notcontains (($name -replace '-\d+\..*$', '') -replace '-', '_')) { continue }
  foreach ($m in [regex]::Matches($part, '(?s)<pre>(.*?)</pre>')) { Add-Text "$name (in the Rust Standard Library)" (& $plain $m.Groups[1].Value) }
}

# Everything built in must be named above, apart from Rust's own parts.
$rust = 'alloc', 'compiler_builtins', 'core', 'panic_abort', 'panic_unwind', 'proc_macro', 'std', 'std_detect', 'sysroot', 'test', 'unwind'
$named = $texts.Values | ForEach-Object { $_ } | ForEach-Object { ($_ -replace '( |-\d+\.).*$', '') -replace '-', '_' }
$left = $built | Where-Object { $_ -notin $rust -and $_ -notlike 'rustc_std_workspace_*' -and $_ -notin $named }
if ($left) { throw "No licence text for: $left" }

$line = '=' * 78
$body = $texts.GetEnumerator() | ForEach-Object { "$line`n$($_.Value -join "`n")`n$line`n`n$($_.Key)`n" }
$all = "Deck itself is under the MIT licence, see LICENSE. It contains the software below, each under its own licence.`n`n" + ($body -join "`n")
if ($all.Contains($HOME)) { throw 'The notices contain your user folder path' }
[IO.File]::WriteAllText($Out, ($all -replace "`n", "`r`n"))
"$($texts.Count) licence texts"
