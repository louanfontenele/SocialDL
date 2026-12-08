# Creates portable.marker next to socialdl.exe so all configs, SQLite data, and managed tools stay inside ./portable-data/
$MarkerPath = Join-Path $PSScriptRoot "portable.marker"
Set-Content -Path $MarkerPath -Value "SocialDL Portable Mode Enabled" -Encoding UTF8
Write-Host "Portable mode enabled: $MarkerPath"
