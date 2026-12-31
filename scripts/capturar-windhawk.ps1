# =====================================================================
#  Captura a configuração do Windhawk deste Windows (mods instalados e
#  ligados, como o "UXTheme hook") para a pasta scripts\windhawk-pronto.
#  O 5-construir-iso coloca essa configuração dentro da ISO, e o Windows
#  novo já sobe com o mod ligado.
#  Rode num Windows onde o Windhawk está funcionando do jeito que você quer.
# =====================================================================
$ErrorActionPreference = 'Stop'
try {
    $dados = Join-Path $env:ProgramData 'Windhawk'
    if (-not (Test-Path $dados)) { throw 'Não achei o Windhawk neste Windows (pasta ProgramData\Windhawk). Instale, ligue o mod "UXTheme hook" e rode de novo.' }

    $destino = Join-Path $PSScriptRoot 'windhawk-pronto'
    if (Test-Path $destino) { Remove-Item $destino -Recurse -Force }
    New-Item -ItemType Directory -Path $destino | Out-Null

    Write-Host 'Copiando os mods e as configurações...'
    & robocopy.exe $dados (Join-Path $destino 'ProgramData') /E /NFL /NDL /NJH /NJS /XD 'UIData' | Out-Null
    & reg.exe export 'HKLM\SOFTWARE\Windhawk' (Join-Path $destino 'windhawk.reg') /y | Out-Null
    if (-not (Test-Path (Join-Path $destino 'windhawk.reg'))) { throw 'Não consegui exportar as configurações do registro.' }

    $tamanho = [math]::Round(((Get-ChildItem $destino -Recurse -File | Measure-Object Length -Sum).Sum / 1MB), 1)
    Write-Host ''
    Write-Host "Pronto! Configuração guardada em: $destino ($tamanho MB)" -ForegroundColor Green
    Write-Host 'Se este não é o PC onde você constrói a ISO, copie a pasta "windhawk-pronto" para a pasta "scripts" de lá.' -ForegroundColor Yellow
}
catch {
    Write-Host ''
    Write-Host "Erro: $($_.Exception.Message)" -ForegroundColor Red
}
Read-Host 'Aperte Enter para fechar'
