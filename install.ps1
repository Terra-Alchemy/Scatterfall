# Copies Scatterfall into its own folder among the shared Adobe plug-ins.
# That folder was set up so this account can write to it, so Windows does not ask.
# To uninstall, delete the folder.
$src = Join-Path $PSScriptRoot 'dist\Scatterfall.aex'
$dst = 'C:\Program Files\Adobe\Common\Plug-ins\7.0\MediaCore\Scatterfall\Scatterfall.aex'
if (-not (Test-Path $src)) { Write-Error "Build first: $src is missing."; exit 1 }
if (Get-Process AfterFX -ErrorAction SilentlyContinue) { Write-Error 'Save your work and close After Effects first.'; exit 1 }
try { Copy-Item -Force -LiteralPath $src -Destination $dst -ErrorAction Stop } catch { Write-Error "Not installed: $_"; exit 1 }
if ((Get-FileHash $src).Hash -eq (Get-FileHash $dst).Hash) { "Installed: $dst" } else { Write-Error 'Not installed.'; exit 1 }
