# Execute com o Dome Launcher em release na tela inicial, sem jogo em execucao.
# Informe -IdProcesso quando houver mais de uma janela do Dome.
[CmdletBinding()]
param(
    [ValidateRange(1, 3600)][int]$Amostras = 30,
    [ValidateRange(0, 3600)][int]$Estabilizacao = 30,
    [int]$IdProcesso = 0
)
$ErrorActionPreference = 'Stop'
$alvos = @(Get-Process -Name 'dome-launcher' -ErrorAction SilentlyContinue |
    Where-Object { $_.MainWindowHandle -ne 0 -and (!$IdProcesso -or $_.Id -eq $IdProcesso) })
if (!$alvos.Count) { throw 'Abra a janela principal do Dome Launcher.' }
if ($alvos.Count -gt 1) { throw 'Ha mais de uma janela. Informe -IdProcesso.' }
$alvo = $alvos[0]
if ($Estabilizacao) { Start-Sleep -Seconds $Estabilizacao }
$leituras = for ($i = 0; $i -lt $Amostras; $i++) {
    $alvo.Refresh()
    if ($alvo.HasExited -or $alvo.MainWindowHandle -eq 0 -or !$alvo.Responding) {
        throw 'A janela do Dome fechou ou parou de responder.'
    }
    $item = Get-CimInstance -ClassName Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess = $($alvo.Id)"
    if ($alvo.HasExited -or $item.WorkingSetPrivate -le 0 -or $item.PrivateBytes -le 0 -or $item.WorkingSet -le 0) {
        throw 'O processo encerrou ou os contadores ficaram indisponiveis.'
    }
    [pscustomobject]@{
        ResidenteTotal = $item.WorkingSet
        Residente = $item.WorkingSetPrivate
        Comprometida = $item.PrivateBytes
    }
    if ($i + 1 -lt $Amostras) { Start-Sleep -Seconds 1 }
}
$ram = $leituras | Measure-Object Residente -Average -Maximum
$total = $leituras | Measure-Object ResidenteTotal -Average -Maximum
$privada = $leituras | Measure-Object Comprometida -Average
# MB decimais para comparar com a referencia de 50 MB.
[pscustomobject]@{
    Processo = $alvo.ProcessName
    Id = $alvo.Id
    Executavel = $alvo.Path
    Amostras = $ram.Count
    MediaResidenteTotalMB = [math]::Round($total.Average / 1e6, 2)
    PicoResidenteTotalMB = [math]::Round($total.Maximum / 1e6, 2)
    MediaResidentePrivadaMB = [math]::Round($ram.Average / 1e6, 2)
    PicoResidentePrivadaMB = [math]::Round($ram.Maximum / 1e6, 2)
    MediaComprometidaPrivadaMB = [math]::Round($privada.Average / 1e6, 2)
    TodasAbaixoDe50MB = $ram.Maximum -lt 50000000
}
