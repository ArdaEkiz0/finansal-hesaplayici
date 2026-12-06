# Acilis testi: derlenen exe'yi gercekten acar, birkac kare cizdirir ve
# hangi cizici/bagdastiriciyla acildigini yazar. GitHub'in Windows
# makinelerinde ekran karti yoktur; bu, sanal makine / Uzak Masaustu
# kosuluyla aynidir.
#   -Exe     : test edilecek exe
#   -Cizici  : bos (varsayilan sira), "wgpu" veya "glow"
#   -BasarisizOlabilir : $true ise acilmamasi CI'yi dusurmez, yalnizca raporlanir
param(
  [Parameter(Mandatory)] [string] $Exe,
  [string] $Cizici = "",
  [bool] $BasarisizOlabilir = $false
)
$ErrorActionPreference = "Stop"
$sonuc = Join-Path $env:RUNNER_TEMP ("acilis-" + [guid]::NewGuid() + ".txt")
$env:FH_ACILIS_TESTI = $sonuc
if ($Cizici) { $env:FH_CIZICI = $Cizici } else { Remove-Item Env:FH_CIZICI -ErrorAction SilentlyContinue }

$p = Start-Process -FilePath $Exe -PassThru
if (-not $p.WaitForExit(90000)) {
  Stop-Process -Id $p.Id -Force
  $metin = "zaman asimi (90 sn)"
} else {
  $metin = if (Test-Path $sonuc) { Get-Content $sonuc -Raw } else { "sonuc dosyasi yok (cikis kodu $($p.ExitCode))" }
}
"--- cizici='$Cizici' ---"
$metin
if ($metin -notmatch '^TAMAM') {
  if ($BasarisizOlabilir) { "(beklenen: bu cizici bu makinede acilamayabilir)" }
  else { throw "Uygulama acilamadi" }
}
