# Copia Atajo a su carpeta y lo pone a arrancar con Windows. Con -Quitar lo deshace.
param([switch]$Quitar)
$ErrorActionPreference = 'Stop'
$dir = "$env:LOCALAPPDATA\Programs\Atajo"; $exe = "$dir\atajo.exe"
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'; $nombre = 'Atajo'
$nuevo = Join-Path $PSScriptRoot 'atajo.exe'  # en la descarga
if (-not (Test-Path $nuevo)) { $nuevo = Join-Path $PSScriptRoot 'target\release\atajo.exe' }  # al compilar

if (Get-Process atajo -EA Ignore) {
    Start-Process $nuevo '--salir' -Wait
    for ($i = 0; $i -lt 50 -and (Get-Process atajo -EA Ignore); $i++) { Start-Sleep -Milliseconds 100 }
}
if ($Quitar) {
    Remove-ItemProperty $run $nombre -EA Ignore
    if (Test-Path $exe) { Remove-Item $exe }
    'Atajo desinstalado. Tus datos siguen en %LOCALAPPDATA%\VisoxKit\Atajo.'
    return
}
New-Item $dir -ItemType Directory -Force | Out-Null
Copy-Item $nuevo $exe -Force
Set-ItemProperty $run $nombre "`"$exe`" --inicio"
Start-Process $exe -WorkingDirectory $env:USERPROFILE
"Instalado en $exe"
