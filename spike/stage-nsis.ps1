[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$target = Join-Path $PSScriptRoot 'src-tauri\target'
$downloads = Join-Path $target 'nsis-downloads'
$nsisZip = Join-Path $downloads 'nsis-3.13.zip'
$utilsZip = Join-Path $downloads 'nsis_tauri_utils.zip'

function Assert-Hash($Path, $Algorithm, $Expected) {
    $observed = (Get-FileHash -LiteralPath $Path -Algorithm $Algorithm).Hash
    if ($observed -notin $Expected) {
        throw "Unexpected $Algorithm for $Path ($observed)"
    }
    Write-Output "$Algorithm verified for $Path"
}

Assert-Hash $nsisZip SHA1 'DB14F8AF2EA346B786C6AE19343F61AAF5E09B8E'
Assert-Hash $utilsZip SHA256 '83AEDE92017AC290A7F2BD606B01950CAB2C0E88093D5F2DC9D2AE83BD94DB96'

$scratch = Join-Path $target ("nsis-stage-" + [guid]::NewGuid())
$nsisStage = Join-Path $scratch 'compiler'
$utilsStage = Join-Path $scratch 'utils'
Expand-Archive -LiteralPath $nsisZip -DestinationPath $nsisStage
Expand-Archive -LiteralPath $utilsZip -DestinationPath $utilsStage
$compiler = @(Get-ChildItem -LiteralPath $nsisStage -File -Recurse -Filter makensis.exe)
if ($compiler.Count -ne 1) {
    throw 'Expected a single top-level makensis.exe in the verified NSIS archive.'
}
$pluginDirectory = Join-Path $compiler[0].Directory.FullName 'Plugins\x86-unicode'
if (!(Test-Path -LiteralPath $pluginDirectory -PathType Container)) {
    throw 'The verified NSIS distribution has no x86-unicode plugin directory.'
}
$dll = @(Get-ChildItem -LiteralPath $utilsStage -File -Recurse -Filter nsis_tauri_utils.dll | Where-Object {
    $bytes = [IO.File]::ReadAllBytes($_.FullName)
    $header = [BitConverter]::ToInt32($bytes, 0x3c)
    [BitConverter]::ToUInt16($bytes, $header + 4) -eq 0x014c
} | Where-Object { $_.Directory.Name -ne 'x86-ansi' })
if ($dll.Count -ne 1) {
    throw 'Expected a single x86 Unicode utility DLL in the verified utility ZIP.'
}
Assert-Hash $dll[0].FullName SHA256 @(
    'FC918620B9B0CF5166BF2D341E961C60A10B27161F668225E6BFF41E5371A8B9',
    'F4987CF181A1B52DCDCE0FC0CE5E1674BEE9B6D10BDA9BFD69E136B36D517014',
    '5DC24F5CEB783D7E90BFBE62548CFBB059B1CB9AD7618CBDBFA28FA5D3B992D6'
)
Copy-Item -LiteralPath $dll[0].FullName -Destination $pluginDirectory
$cache = Join-Path $target '.tauri'
$destination = Join-Path $cache 'NSIS-3.13'
if (Test-Path -LiteralPath $destination) {
    throw "The compiler cache already exists at $destination. Use a fresh workspace cache or inspect the existing contents before proceeding."
}
New-Item -ItemType Directory -Force -Path $cache | Out-Null
Move-Item -LiteralPath $compiler[0].Directory.FullName -Destination $destination
Write-Output "Staged verified compiler and plugin at $destination"
