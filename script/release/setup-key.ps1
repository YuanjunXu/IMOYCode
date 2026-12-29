# Run on the Windows maintainer's machine with PowerShell 7. Never print private key material.
[CmdletBinding()]
param([switch] $ConfigureGitHub)
$ErrorActionPreference = 'Stop'
if (-not $IsWindows) { throw 'This helper uses Windows DPAPI. Run it in PowerShell 7 on Windows.' }
$repo = 'YuanjunXu/IMOYCode'
$folder = Join-Path $env:LOCALAPPDATA 'IMOYCode/release'
$file = Join-Path $folder 'windows-ed25519.dpapi'
if ($ConfigureGitHub) {
    $visibility = gh repo view $repo --json visibility --jq .visibility
    if ($LASTEXITCODE -or $visibility -ne 'PUBLIC') { throw 'Public GitHub Releases must be accessible to desktop clients.' }
    $remoteKey = gh api --paginate "repos/$repo/actions/variables" --jq '.variables[] | select(.name == "IMOY_UPDATE_PUBLIC_KEY") | .value'
    if ($LASTEXITCODE) { throw 'Cannot read repository variables.' }
    $secrets = gh api --paginate "repos/$repo/actions/secrets" --jq '.secrets[].name'
    if ($LASTEXITCODE) { throw 'Cannot list repository secret names.' }
    if ($secrets -contains 'IMOY_UPDATE_PRIVATE_KEY') { throw 'Refusing to replace an existing signing secret.' }
    if ($remoteKey -and -not (Test-Path -LiteralPath $file)) { throw 'Restore the existing signing key before continuing.' }
}
if (-not (Test-Path -LiteralPath $file)) {
    $encoded = node -e "process.stdout.write(require('node:crypto').generateKeyPairSync('ed25519').privateKey.export({type:'pkcs8',format:'der'}).toString('base64'))"
    if ($LASTEXITCODE -or -not $encoded) { throw 'Key generation failed.' }
    $secure = ConvertTo-SecureString -AsPlainText -Force $encoded
    $encoded = $null
    New-Item -ItemType Directory -Force -Path $folder | Out-Null
    ConvertFrom-SecureString $secure | Out-File -LiteralPath $file -Encoding ascii -NoClobber
}
$secure = Get-Content -LiteralPath $file -Raw | ForEach-Object { ConvertTo-SecureString $_.Trim() }
try {
    $encoded = ConvertFrom-SecureString $secure -AsPlainText
    $public = $encoded | node -e "const c=require('node:crypto'); const key=c.createPrivateKey({key:Buffer.from(require('node:fs').readFileSync(0,'utf8').trim(),'base64'),type:'pkcs8',format:'der'}); console.log(Buffer.from(c.createPublicKey(key).export({format:'jwk'}).x,'base64url').toString('hex'))"
    if ($LASTEXITCODE -or $public -cnotmatch '^[a-f0-9]{64}$') { throw 'Cannot read the public key.' }
    Write-Host "IMOY_UPDATE_PUBLIC_KEY=$public"
    if ($ConfigureGitHub) {
        if ($remoteKey -and $remoteKey -cne $public) { throw 'Public key mismatch. Refusing to change the release identity.' }
        gh variable set IMOY_UPDATE_PUBLIC_KEY --repo $repo --body $public
        if ($LASTEXITCODE) { throw 'Cannot set the public key variable.' }
        $encoded | gh secret set IMOY_UPDATE_PRIVATE_KEY --repo $repo
        if ($LASTEXITCODE) { throw 'Cannot configure the signing secret. Retry with the same Windows account.' }
        Write-Host "Signing is configured for $repo. No release was created."
    }
} finally {
    $encoded = $null
    $secure.Dispose()
}
