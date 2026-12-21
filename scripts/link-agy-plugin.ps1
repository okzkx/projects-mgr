[CmdletBinding()]
param(
  [switch]$SkipBuild,
  [switch]$CheckOnly
)

$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent $PSScriptRoot
$parentDir = Split-Path -Parent $repoRoot
$pluginDirName = Split-Path -Leaf $repoRoot

function Normalize-PathKey([string]$p) {
  if ([string]::IsNullOrWhiteSpace($p)) { return '' }
  return $p.Trim().Replace('\', '/').TrimEnd('/').ToLowerInvariant()
}

Write-Host "[projects-mgr] 仓库目录：$repoRoot"

# 1. 构建双端前端（含单文件 dist/agy-app.html）与纯 Rust 无头 MCP 二进制
if (-not $SkipBuild -and -not $CheckOnly) {
  Push-Location $repoRoot
  try {
    Write-Host "[projects-mgr] 正在构建前端（npm run build:all）..."
    npm run build:all
    if ($LASTEXITCODE -ne 0) {
      throw "npm run build:all 失败（exit=$LASTEXITCODE）"
    }

    Write-Host "[projects-mgr] 正在构建纯 Rust 无头 MCP Server（cargo build --release --bin projects-mgr-mcp）..."
    cargo build --release --bin projects-mgr-mcp
    if ($LASTEXITCODE -ne 0) {
      throw "cargo build --release --bin projects-mgr-mcp 失败（exit=$LASTEXITCODE）"
    }
  } finally {
    Pop-Location
  }
}

# 2. 校验产物存在与体积上限
$agyHtmlPath = Join-Path $repoRoot 'dist\agy-app.html'
$mcpExePath = Join-Path $repoRoot 'target\release\projects-mgr-mcp.exe'

if (-not (Test-Path -LiteralPath $agyHtmlPath)) {
  throw "缺少单文件界面：$agyHtmlPath（请去掉 -SkipBuild 重新执行）"
}
$htmlSize = (Get-Item -LiteralPath $agyHtmlPath).Length
if ($htmlSize -le 0 -or $htmlSize -ge 10485760) {
  throw "dist/agy-app.html 体积异常（$htmlSize bytes，必须 > 0 且 < 10 MiB）"
}
if (-not (Test-Path -LiteralPath $mcpExePath)) {
  throw "缺少纯 Rust 无头 MCP 二进制：$mcpExePath（请去掉 -SkipBuild 重新执行）"
}
$exeSize = (Get-Item -LiteralPath $mcpExePath).Length
Write-Host ("[projects-mgr] 产物就绪：dist/agy-app.html ({0:N0} bytes), projects-mgr-mcp.exe ({1:N0} bytes)" -f $htmlSize, $exeSize)

# 3. 幂等更新 ~/.gemini/config/plugins.json（绝不触碰 config.json，完整保留其他插件）
$geminiConfigDir = Join-Path $env:USERPROFILE '.gemini\config'
$pluginsJsonPath = Join-Path $geminiConfigDir 'plugins.json'
if (-not (Test-Path -LiteralPath $pluginsJsonPath)) {
  if ($CheckOnly) {
    throw "未找到本机 plugins.json：$pluginsJsonPath"
  }
  New-Item -ItemType Directory -Force -Path $geminiConfigDir | Out-Null
  $rootObj = [pscustomobject]@{ entries = @() }
} else {
  $rawJson = Get-Content -LiteralPath $pluginsJsonPath -Raw -Encoding UTF8
  $rootObj = $rawJson | ConvertFrom-Json
  if (-not $rootObj.entries) {
    $rootObj | Add-Member -NotePropertyName entries -NotePropertyValue @() -Force
  }
}

$parentKey = Normalize-PathKey $parentDir
$parentSlash = $parentDir.Replace('\', '/')
$entriesList = @($rootObj.entries)
$matchedEntry = $null
foreach ($entry in $entriesList) {
  if ((Normalize-PathKey $entry.path) -eq $parentKey) {
    $matchedEntry = $entry
    break
  }
}

$changed = $false
if ($null -eq $matchedEntry) {
  if (-not $CheckOnly) {
    $newEntry = [pscustomobject]@{
      path         = $parentSlash
      include_only = @($pluginDirName)
    }
    $entriesList = @($entriesList + $newEntry)
    $rootObj.entries = $entriesList
    $changed = $true
  }
} else {
  $curList = @($matchedEntry.include_only | Where-Object { -not [string]::IsNullOrWhiteSpace($_) })
  $alreadyPresent = $false
  foreach ($item in $curList) {
    if ($item.Trim().ToLowerInvariant() -eq $pluginDirName.ToLowerInvariant()) {
      $alreadyPresent = $true
      break
    }
  }
  if (-not $alreadyPresent) {
    if ($CheckOnly) {
      Write-Warning "[projects-mgr] $pluginsJsonPath 尚未包含 $pluginDirName"
    } else {
      $matchedEntry.include_only = @($curList + $pluginDirName)
      $changed = $true
    }
  }
}

if ($changed) {
  $outJson = ConvertTo-Json -InputObject $rootObj -Depth 6
  [System.IO.File]::WriteAllText($pluginsJsonPath, $outJson + "`r`n", [System.Text.UTF8Encoding]::new($false))
  Write-Host "[projects-mgr] 已将 `"$pluginDirName`" 幂等写入 $pluginsJsonPath（其余插件与配置完全保留）。"
} elseif (-not $CheckOnly) {
  Write-Host "[projects-mgr] `"$pluginDirName`" 已存在于 $pluginsJsonPath，无需重复写入。"
}

# 4. 若当前处于 Antigravity 会话，只读调用 GetAllPlugins 核验发现结果（严格字段投影）
if ($env:ANTIGRAVITY_LS_ADDRESS) {
  $headers = @{}
  if ($env:ANTIGRAVITY_CSRF_TOKEN) {
    $headers['x-codeium-csrf-token'] = $env:ANTIGRAVITY_CSRF_TOKEN
  }
  $wsUri = 'file:///' + $repoRoot.Replace('\', '/')
  $body = @{ workspaceUris = @($wsUri) } | ConvertTo-Json -Compress
  try {
    $resp = Invoke-RestMethod -Method Post `
      -Uri "http://$($env:ANTIGRAVITY_LS_ADDRESS)/exa.language_server_pb.LanguageServerService/GetAllPlugins" `
      -ContentType 'application/json' `
      -Headers $headers `
      -Body $body `
      -TimeoutSec 8
    $found = @($resp.plugins | Where-Object { $_ -and $_.name -eq 'projects-mgr' } | ForEach-Object {
      [pscustomobject]@{
        name     = $_.name
        dir      = if ($_.path) { ($_.path.TrimEnd('/', '\') -split '[/\\]')[-1] } else { '' }
        disabled = [bool]$_.disabled
        skills   = @($_.skills | Where-Object { $_ } | ForEach-Object { $_.name })
        hooks    = [bool]($_.hooksJson -and $_.hooksJson.Length -gt 0)
        mcp      = @($_.mcpServers | Where-Object { $_ } | ForEach-Object { $_.serverName })
      }
    })
    if ($found.Count -gt 0) {
      Write-Host "[projects-mgr] Antigravity GetAllPlugins 实时发现成功："
      ConvertTo-Json -InputObject $found -Depth 4
    } else {
      Write-Warning "[projects-mgr] GetAllPlugins 暂未返回 projects-mgr（可能需要刷新或重启 Antigravity 插件目录缓存）。"
    }
  } catch {
    Write-Warning "[projects-mgr] 查询 GetAllPlugins 失败：$($_.Exception.Message)"
  }
} else {
  Write-Host "[projects-mgr] 未检测到 ANTIGRAVITY_LS_ADDRESS，跳过在线 GetAllPlugins 探测。"
}
