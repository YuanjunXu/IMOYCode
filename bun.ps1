$ErrorActionPreference = 'Stop'
$version = (Get-Content -LiteralPath "$PSScriptRoot/package.json" -Raw | ConvertFrom-Json).packageManager.Split('@')[1]
$platform = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString().ToLowerInvariant()
$package = "@oven/bun-windows-$platform"
$tools = Join-Path $PSScriptRoot ".cache/bun-$version"
$bin = Join-Path $tools "node_modules/$package/bin"
$exe = Join-Path $bin 'bun.exe'

if (!(Test-Path -LiteralPath $exe)) {
    npm install --prefix $tools --ignore-scripts --no-audit --no-fund "$package@$version"
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}

$previous = $env:PATH
try {
    $env:PATH = "$bin;$previous"
    & $exe @args
    $status = $LASTEXITCODE
} finally {
    $env:PATH = $previous
}
exit $status
