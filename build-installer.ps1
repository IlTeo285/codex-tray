param([string]$MakeNsis = 'makensis.exe', [string]$CrtDll)
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    $target = 'x86_64-pc-windows-msvc'
    $buildArgs = @()
    if ((rustc -vV) -notcontains "host: $target") { $buildArgs = @("--target", $target) }
    $artifacts = cargo build --locked --release @buildArgs --message-format=json-render-diagnostics
    if ($LASTEXITCODE) { throw 'Compilazione Rust non riuscita' }
    $metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    $binary = ($artifacts | ConvertFrom-Json | Where-Object { $_.target.name -eq "codex-tray" -and $_.executable }).executable
    $pe = [IO.File]::ReadAllBytes($binary)
    if ([BitConverter]::ToUInt16($pe, [BitConverter]::ToInt32($pe, 60) + 4) -ne 0x8664) { throw "Serve una build Windows x64." }
    if (!$CrtDll) {
        $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
        $CrtDll = & $vswhere -latest -products '*' -find 'VC\Redist\MSVC\**\x64\Microsoft.VC*.CRT\vcruntime140.dll' |
            Where-Object { $_ -notmatch '\\(onecore|debug_nonredist)\\' } | Select-Object -Last 1
    }
    if (!$CrtDll -or !(Test-Path -LiteralPath $CrtDll -PathType Leaf)) { throw 'Specificare -CrtDll con il runtime redistribuibile MSVC x64.' }
    New-Item -ItemType Directory dist -Force | Out-Null
    & $MakeNsis /V2 "/DTRAY_EXE=$binary" "/DCRT_DLL=$CrtDll" "/DVERSION=$($metadata.packages[0].version)" installer.nsi
    if ($LASTEXITCODE) { throw 'Creazione installer non riuscita' }
    Get-Item dist/Ambienti-Codex-Setup-x64.exe
} finally { Pop-Location }

