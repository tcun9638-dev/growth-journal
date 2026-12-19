# Build and export only. This script never connects to a device.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Push-Location -LiteralPath $root
try {
    $localTools = Get-ChildItem -Path '..\..\STM32CubeIDE_2.2.0\STM32CubeIDE\plugins\*\tools\bin\arm-none-eabi-objcopy.exe' -ErrorAction SilentlyContinue
    if ($localTools) {
        $bin = ($localTools | Select-Object -First 1).DirectoryName
    } else {
        $bin = Split-Path -Parent (Get-Command arm-none-eabi-objcopy.exe).Source
    }
    $objcopy = Join-Path $bin 'arm-none-eabi-objcopy.exe'
    $size = Join-Path $bin 'arm-none-eabi-size.exe'
    cargo firmware --offline --locked --target-dir target
    if ($LASTEXITCODE -ne 0) { throw 'Cargo build failed' }
    $release = 'target\thumbv8m.main-none-eabihf\release'
    $out = New-Item -ItemType Directory -Path 'target\firmware' -Force
    $programs = @('c562') + @(Get-ChildItem -LiteralPath 'examples' -Filter '*.rs' -File | ForEach-Object { $_.BaseName })
    foreach ($name in $programs) {
        $src = if ($name -eq 'c562') { Join-Path $release $name } else { Join-Path "$release\examples" $name }
        $elf = Join-Path $out.FullName "$name.elf"
        $hex = Join-Path $out.FullName "$name.hex"
        Copy-Item -LiteralPath $src -Destination $elf -Force
        & $objcopy -O ihex $elf $hex
        if ($LASTEXITCODE -ne 0) { throw "Failed to export $name" }
        & $size $elf
        if ($LASTEXITCODE -ne 0) { throw "Cannot read $elf" }
    }
    Write-Output "ELF and HEX files: $($out.FullName)"
} finally {
    Pop-Location
}
