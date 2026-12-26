# Build and stage the one Windows release asset. Run with PowerShell 7.
param(
    [Parameter(Mandatory)][string]$ReleaseTag,
    [string]$CertificateThumbprint = $env:WINDOWS_SIGNING_THUMBPRINT
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    $version = (Get-Content -Raw package.json | ConvertFrom-Json).version
    $configVersion = (Get-Content -Raw src-tauri/tauri.conf.json | ConvertFrom-Json).version
    $manifest = Get-Content -Raw src-tauri/Cargo.toml
    $cargoVersion = [regex]::Match($manifest, '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
    if ($version -cnotmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$' -or
        $ReleaseTag -cne "v$version" -or $version -cne $configVersion -or $version -cne $cargoVersion) {
        throw 'Package, Cargo and Tauri versions must match the stable release tag.'
    }

    $exeName = "TEKNAL-STUDIO-Y2-Updater-$version-windows-x64-setup.exe"
    $output = Join-Path $root "release/$ReleaseTag/$exeName"
    if (Test-Path -LiteralPath $output) {
        throw "The Windows release asset already exists at $output."
    }

    $target = 'x86_64-pc-windows-msvc'
    $targetDir = $env:CARGO_TARGET_DIR
    if (-not $targetDir) { $targetDir = Join-Path $root 'src-tauri/target' }
    $bundle = Join-Path $targetDir "$target/release/bundle/nsis"
    $argsForTauri = @('tauri', 'build', '--target', $target, '--bundles', 'nsis')
    $signConfig = $null

    try {
        & (Join-Path $root 'flasher/build.ps1')
        if ($CertificateThumbprint) {
            if ($CertificateThumbprint -notmatch '^[A-Fa-f0-9]{40}$') {
                throw 'Use the certificate thumbprint from the Windows certificate store.'
            }
            $signTool = Get-Command signtool.exe -CommandType Application -ErrorAction SilentlyContinue
            if (-not $signTool) {
                throw 'Put the Windows SDK signtool.exe on PATH to build a signed release.'
            }
            $timestamp = 'http://timestamp.digicert.com'
            & $signTool.Source sign /sha1 $CertificateThumbprint /fd SHA256 /tr $timestamp /td SHA256 src-tauri/binaries/y2-flash/y2-flash.exe
            if ($LASTEXITCODE -ne 0) { throw 'The flasher could not be signed.' }

            $signConfig = Join-Path $root "src-tauri/target/y2-signing-$([Guid]::NewGuid()).json"
            New-Item -ItemType Directory -Force (Split-Path -Parent $signConfig) | Out-Null
            @{ bundle = @{ windows = @{
                certificateThumbprint = $CertificateThumbprint
                digestAlgorithm = 'sha256'
                timestampUrl = $timestamp
                tsp = $true
            } } } | ConvertTo-Json -Depth 5 | Set-Content -Encoding utf8 $signConfig
            $argsForTauri += @('--config', $signConfig)
        }

        # Remove the previous generated bundle so stale output cannot be staged.
        if (Test-Path -LiteralPath $bundle) { Remove-Item -LiteralPath $bundle -Recurse -Force }
        & pnpm @argsForTauri
        if ($LASTEXITCODE -ne 0) { throw 'The Tauri NSIS build failed.' }

        $installers = @(Get-ChildItem -LiteralPath $bundle -Filter '*.exe' -File)
        if ($installers.Count -ne 1 -or $installers[0].Name -cnotlike "*_${version}_x64-setup.exe") {
            throw 'Expected one x64 NSIS setup executable matching the package version.'
        }
        if ($CertificateThumbprint) {
            $signature = Get-AuthenticodeSignature -LiteralPath $installers[0].FullName
            if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Thumbprint -ine $CertificateThumbprint) {
                throw 'The installer signature does not match the requested publisher.'
            }
        }
        New-Item -ItemType Directory -Force (Split-Path -Parent $output) | Out-Null
        Copy-Item -LiteralPath $installers[0].FullName -Destination $output
        Get-FileHash -LiteralPath $output -Algorithm SHA256
    } finally {
        if ($signConfig -and (Test-Path -LiteralPath $signConfig)) {
            Remove-Item -LiteralPath $signConfig -Force
        }
    }
} finally {
    Pop-Location
}
