# Compila Visok en modo release para Windows de 64 bits.
$ErrorActionPreference = "Stop"

Write-Host "Compilando Visok (release)..." -ForegroundColor Cyan

cargo build --release --target x86_64-pc-windows-msvc

$exe = "target\x86_64-pc-windows-msvc\release\Visok.exe"
if (-not (Test-Path $exe)) {
    Write-Host "No se encontró el ejecutable compilado." -ForegroundColor Red
    exit 1
}

New-Item -ItemType Directory -Force -Path dist | Out-Null
Copy-Item $exe dist/
if (Test-Path README.md) { Copy-Item README.md dist/ }
Compress-Archive -Path dist/* -DestinationPath Visok.zip -Force

Write-Host "Listo: dist\Visok.exe y Visok.zip" -ForegroundColor Green
