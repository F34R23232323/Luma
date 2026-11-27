# PowerShell 7+. Tokens stay in environment variables, not command arguments.
param([Parameter(Mandatory=$true)][string]$File,
      [ValidateSet('private','unlisted','public')][string]$Visibility='private')
$ErrorActionPreference='Stop'
if (!$env:LUMA_URL -or !$env:LUMA_TOKEN) { throw 'Set LUMA_URL and LUMA_TOKEN first.' }
$base=[Uri]$env:LUMA_URL
if ($base.Scheme -notin @('https','http') -or $base.UserInfo -or $base.Query -or $base.Fragment -or $base.AbsolutePath -ne '/') { throw 'Use the root URL of your Luma instance.' }
$headers=@{Authorization="Bearer $env:LUMA_TOKEN"}
Invoke-RestMethod -Method Post -Uri ($base.AbsoluteUri.TrimEnd('/')+"/api/v1/upload?visibility=$Visibility") -Headers $headers -Form @{file=Get-Item -LiteralPath $File} -MaximumRedirection 0 -TimeoutSec 60 | ConvertTo-Json
