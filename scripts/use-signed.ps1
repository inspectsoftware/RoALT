param(
    [Parameter(Mandatory)][string]$Signed,
    [Parameter(Mandatory)][string]$Destination,
    [Parameter(Mandatory)][string]$Policy
)
$ErrorActionPreference = 'Stop'

$signature = Get-AuthenticodeSignature -LiteralPath $Signed
if (-not $signature.SignerCertificate -or $signature.Status -in 'NotSigned', 'HashMismatch') {
    throw "$Signed has no usable signature: $($signature.Status)"
}
if ($Policy -eq 'release-signing') {
    if ($signature.Status -ne 'Valid') { throw "$Signed is not trusted by Windows: $($signature.StatusMessage)" }
    if (-not $signature.TimeStamperCertificate) { throw "$Signed has no timestamp: its signature would expire with the certificate" }
    if ($signature.SignerCertificate.Subject -notmatch 'SignPath Foundation') { throw "$Signed is signed by $($signature.SignerCertificate.Subject)" }
}
Copy-Item -LiteralPath $Signed -Destination $Destination -Force
Write-Host "$Destination is signed by $($signature.SignerCertificate.Subject) ($($signature.Status))"
