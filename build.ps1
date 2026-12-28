# Usage: ./build.ps1 build --release | ./build.ps1 test
# Rust's bundled GNU dlltool needs an assembler it does not ship, so use LLVM's from the llvm-tools component.
# GNU ld builds a crashing exe from LLVM's import libraries, so link with the bundled lld.
$ErrorActionPreference = 'Stop'
$bin = "$(rustc +stable-x86_64-pc-windows-gnu --print sysroot)\lib\rustlib\x86_64-pc-windows-gnu\bin"
$tool = "$PSScriptRoot\tools\llvm-dlltool.exe"
if (-not (Test-Path $tool)) {
  rustup component add llvm-tools --toolchain stable-x86_64-pc-windows-gnu
  New-Item -ItemType Directory -Force "$PSScriptRoot\tools" | Out-Null
  Copy-Item "$bin\llvm-ar.exe" $tool
}
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS = "-Cdlltool=$tool -Clinker=$bin\rust-lld.exe -Clinker-flavor=ld.lld"
$rest = @($args | Select-Object -Skip 1)
cargo $args[0] --manifest-path "$PSScriptRoot\Cargo.toml" @rest
$code = $LASTEXITCODE
# deck.exe needs Microsoft's WebView2 loader beside it.
foreach ($p in 'debug', 'release') {
  $dll = Get-ChildItem "$PSScriptRoot\target\$p\build\webview2-com-sys*" -Recurse -Filter WebView2Loader.dll -ErrorAction SilentlyContinue |
    Where-Object { $_.Directory.Name -eq 'x64' } | Select-Object -First 1
  if ($dll -and -not (Test-Path "$PSScriptRoot\target\$p\WebView2Loader.dll")) { Copy-Item $dll.FullName "$PSScriptRoot\target\$p" }
}
exit $code
