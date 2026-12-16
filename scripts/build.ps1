$ErrorActionPreference = "Stop"
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        $cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
        if (Test-Path $cargoBin) {
            $env:PATH = "$cargoBin;$env:PATH"
        }
    }

    $toolchain = $env:CARGO_TOOLCHAIN
    if (-not $toolchain) {
        if (Get-Command cl.exe -ErrorAction SilentlyContinue) {
            $toolchain = $null
        } else {
            $toolchain = "stable-x86_64-pc-windows-gnu"
        }
    }

    if ($toolchain) {
        cargo "+$toolchain" test
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        cargo "+$toolchain" build --release --target wasm32-wasip2
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    } else {
        cargo test
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        cargo build --release --target wasm32-wasip2
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }

    New-Item -ItemType Directory -Force dist | Out-Null
    Copy-Item "target\wasm32-wasip2\release\openidea_rainbow_brackets.wasm" "dist\plugin.wasm" -Force
    Write-Output "Built dist\plugin.wasm"
} finally {
    Pop-Location
}
