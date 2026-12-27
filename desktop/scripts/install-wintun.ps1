# The signed upstream DLL stays unmodified and is fetched only at install time.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
Add-Type -AssemblyName System.IO.Compression.FileSystem
$url = 'https://www.wintun.net/builds/wintun-0.14.1.zip'
$expected = '07c256185d6ee3652e09fa55c0b673e2624b565e02c4b9091c79ca7d2f24ef51'
$zip = Join-Path $PSScriptRoot 'wintun-0.14.1.zip'
$dest = Join-Path $PSScriptRoot 'wintun.dll.new'
try {
    Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $zip -TimeoutSec 90
    if ((Get-FileHash -Algorithm SHA256 -LiteralPath $zip).Hash -ne $expected) {
        throw 'Wintun checksum mismatch'
    }
    $archive = [IO.Compression.ZipFile]::OpenRead($zip)
    try {
        $dll = $archive.GetEntry('wintun/bin/amd64/wintun.dll')
        $license = $archive.GetEntry('wintun/LICENSE.txt')
        if (!$dll -or !$license) { throw 'Missing Wintun files' }
        [IO.Compression.ZipFileExtensions]::ExtractToFile($dll, $dest, $true)
        [IO.Compression.ZipFileExtensions]::ExtractToFile($license, (Join-Path $PSScriptRoot 'Wintun-LICENSE.txt'), $true)
    } finally {
        $archive.Dispose()
    }
    Move-Item -LiteralPath $dest -Destination (Join-Path $PSScriptRoot 'wintun.dll') -Force
} finally {
    Remove-Item -LiteralPath $zip,$dest -ErrorAction SilentlyContinue
}
