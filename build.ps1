param([ValidateSet('x64','x86')][string]$Architecture = 'x64')
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

function Assert-PeArchitecture([string]$Path, [uint16]$Expected) {
    $reader = [IO.BinaryReader]::new([IO.File]::OpenRead((Resolve-Path -LiteralPath $Path)))
    try {
        $reader.BaseStream.Position = 0x3c
        $reader.BaseStream.Position = $reader.ReadUInt32() + 4
        $actual = $reader.ReadUInt16()
        if ($actual -ne $Expected) { throw "Wrong architecture in $Path (PE machine $actual)" }
    } finally { $reader.Dispose() }
}

$cargo = 'cargo'
if (Test-Path '.tools/cargo/bin/cargo.exe') {
    $cargo = Join-Path $PSScriptRoot '.tools/cargo/bin/cargo.exe'
    $env:CARGO_HOME = Join-Path $PSScriptRoot '.tools/cargo'
    $env:RUSTUP_HOME = Join-Path $PSScriptRoot '.tools/rustup'
}

if (Test-Path '.tools/mingw/bin/gcc.exe') {
    # Cargo host build scripts need the same space-safe GCC invocation during cross compilation.
    $hostLinker = Join-Path $PSScriptRoot '.tools/host-linker.cmd'
    [IO.File]::WriteAllText($hostLinker, "@echo off`r`n" + '"%~dp0mingw\bin\gcc.exe" -no-canonical-prefixes %*' + "`r`n", [Text.Encoding]::ASCII)
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = Join-Path $PSScriptRoot '.tools/host-linker.cmd'
    $env:PATH = (Join-Path $PSScriptRoot '.tools/mingw/bin') + ';' + $env:PATH
}

if ($Architecture -eq 'x86') {
    $compilerBin = Join-Path $PSScriptRoot '.tools/mingw-x86/mingw32/bin'
    if (!(Test-Path "$compilerBin/gcc.exe")) { throw 'Missing x86 MinGW compiler. See docs/build-windows.md.' }
    $env:CARGO_TARGET_I686_PC_WINDOWS_GNU_LINKER = Join-Path $compilerBin 'gcc.exe'
    $env:CC_i686_pc_windows_gnu = Join-Path $compilerBin 'gcc.exe'
    $env:AR_i686_pc_windows_gnu = Join-Path $compilerBin 'ar.exe'
    $env:RUSTFLAGS = '-C link-arg=-no-canonical-prefixes'
    $release = 'target/i686-pc-windows-gnu/release'
    $destination = 'dist/x86'
    $vendor = 'vendor/yt-dlp-x86'
    $helperName = 'yt-dlp_x86.exe'
    $machine = 0x14c
    & $cargo build --release --locked --target i686-pc-windows-gnu
} else {
    if (Test-Path '.tools/mingw/bin/gcc.exe') {
        $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = Join-Path $PSScriptRoot '.tools/host-linker.cmd'
        $env:RUSTFLAGS = '-C link-arg=-no-canonical-prefixes'
    }
    $release = 'target/release'
    $destination = 'dist'
    $vendor = 'vendor/yt-dlp'
    $helperName = 'yt-dlp.exe'
    $machine = 0x8664
    & $cargo build --release --locked
}
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$loader = Get-ChildItem "$release/build/webview2-com-sys-*/out/$Architecture/WebView2Loader.dll" | Select-Object -First 1
if (!$loader) { throw "Missing $Architecture WebView2 loader" }
Assert-PeArchitecture "$release/ez-karaoke-hub.exe" $machine
Assert-PeArchitecture $loader.FullName $machine
Assert-PeArchitecture "$vendor/yt-dlp.exe" $machine
$sumLine = Get-Content "$vendor/SHA2-256SUMS" | Where-Object { ($_ -split '\s+')[-1] -eq $helperName } | Select-Object -First 1
if (!$sumLine) { throw "Missing upstream checksum for $helperName" }
$expectedHash = ($sumLine -split '\s+')[0]
if ((Get-FileHash "$vendor/yt-dlp.exe" -Algorithm SHA256).Hash -ne $expectedHash) { throw 'YouTube helper checksum mismatch' }

New-Item -ItemType Directory -Force $destination | Out-Null
Copy-Item -LiteralPath $loader.FullName -Destination "$release/WebView2Loader.dll" -Force
Copy-Item -LiteralPath "$release/ez-karaoke-hub.exe" -Destination "$destination/EZ Karaoke Hub.exe" -Force
Copy-Item -LiteralPath "$release/ez-karaoke-hub.exe" -Destination "$destination/EZ Karaoke Child.exe" -Force
Copy-Item -LiteralPath $loader.FullName -Destination "$destination/WebView2Loader.dll" -Force
foreach ($toolsDestination in @("$destination/tools","$release/tools")) {
    New-Item -ItemType Directory -Force $toolsDestination | Out-Null
    Copy-Item "$vendor/*" $toolsDestination -Force
}
Copy-Item -LiteralPath 'README.md' -Destination "$destination/README.md" -Force
New-Item -ItemType Directory -Force "$destination/docs" | Out-Null
Copy-Item 'docs/*' "$destination/docs/" -Force
@{architecture=$Architecture;minimumWindows='Windows 10';target=if ($Architecture -eq 'x86') {'i686-pc-windows-gnu'} else {'x86_64-pc-windows-gnu'};exeSha256=(Get-FileHash "$destination/EZ Karaoke Hub.exe").Hash;loaderSha256=(Get-FileHash "$destination/WebView2Loader.dll").Hash;youtubeHelperSha256=$expectedHash} | ConvertTo-Json | Set-Content -Encoding UTF8 "$destination/build-info.json"
Write-Host "Packaged $Architecture in $destination"
exit 0
