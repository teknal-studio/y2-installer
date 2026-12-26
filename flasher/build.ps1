# Build the pinned headless flasher on Windows x64.
$ErrorActionPreference = 'Stop'

function Invoke-Checked {
    param([string]$Program, [string[]]$Arguments)
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "$Program exited with code $LASTEXITCODE."
    }
}

if (-not $IsWindows -or [Runtime.InteropServices.RuntimeInformation]::OSArchitecture -ne 'X64') {
    throw 'Run this script with PowerShell 7 on Windows x64.'
}

$git = (Get-Command git.exe -CommandType Application).Source
$gitRoot = Split-Path -Parent (Split-Path -Parent $git)
$bash = Join-Path $gitRoot 'bin/bash.exe'
if (-not (Test-Path -LiteralPath $bash)) {
    throw 'Install Git for Windows with Bash, and make git.exe available on PATH.'
}

Push-Location $PSScriptRoot
try {
    $pins = ConvertFrom-StringData (Get-Content -Raw PIN)
    Invoke-Checked $bash @('./fetch.sh')

    $revision = & $git -C upstream rev-parse HEAD
    if ($LASTEXITCODE -ne 0 -or $revision -cne $pins.commit) {
        throw 'The upstream checkout does not match flasher/PIN.'
    }

    Invoke-Checked uv @('venv', '--clear', '--python', $pins.python, '.venv')
    $python = Join-Path $PSScriptRoot '.venv/Scripts/python.exe'
    Invoke-Checked uv @('pip', 'install', '--python', $python, '-r', 'requirements.txt')
    Invoke-Checked $python @('-m', 'PyInstaller', '--noconfirm', '--clean', '--log-level', 'WARN',
        '--workpath', 'build', '--distpath', 'dist', 'y2-flash.spec')

    $built = Join-Path $PSScriptRoot 'dist/y2-flash'
    foreach ($file in @('y2-flash.exe', '_internal/libusb-1.0.dll')) {
        if (-not (Test-Path -LiteralPath (Join-Path $built $file) -PathType Leaf)) {
            throw "The frozen flasher is missing $file."
        }
    }

    $binaries = Join-Path $PSScriptRoot '../src-tauri/binaries'
    New-Item -ItemType Directory -Force $binaries | Out-Null
    $output = Join-Path $binaries 'y2-flash'
    $staging = Join-Path $binaries ([Guid]::NewGuid().ToString())
    $backup = "$staging-previous"
    try {
        Copy-Item -LiteralPath $built -Destination $staging -Recurse
        if (Test-Path -LiteralPath $output) {
            Move-Item -LiteralPath $output -Destination $backup
        }
        try {
            Move-Item -LiteralPath $staging -Destination $output
        } catch {
            if (Test-Path -LiteralPath $backup) {
                Move-Item -LiteralPath $backup -Destination $output
            }
            throw
        }
        if (Test-Path -LiteralPath $backup) {
            Remove-Item -LiteralPath $backup -Recurse -Force
        }
    } finally {
        if (Test-Path -LiteralPath $staging) {
            Remove-Item -LiteralPath $staging -Recurse -Force
        }
    }
    Write-Output "Built $output"
} finally {
    Pop-Location
}
