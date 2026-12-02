#Requires -Version 5.1
<#
.SYNOPSIS
  Signiert fenestra.exe mit dem Latinum-Zertifikat (Authenticode, SHA-256).

.DESCRIPTION
  Zertifikat (PFX mit Code-Signing-Zweck), in dieser Reihenfolge:
    1. Umgebung: LATINUM_SIGN_PFX und LATINUM_SIGN_PASSWORD, optional LATINUM_SIGN_TIMESTAMP
       (so in der CI: package.yml legt die PFX aus dem Secret LATINUM_SIGN_PFX_BASE64 ab),
    2. Datei %USERPROFILE%\.keystores\latinum-codesign.properties mit den Schlüsseln
       pfxFile, pfxPassword und optional timestamp (pfxFile relativ zur Datei möglich).
       -PropertiesFile '' schaltet das ab.
  Dasselbe Zertifikat signiert alle Latinum-Apps; sein öffentlicher Teil liegt als
  packaging\latinum-codesign.cer im Repository. Übernommen aus Castellans packaging\sign.ps1.
  Ohne Zertifikat gibt es eine Warnung, und die Dateien bleiben unsigniert (Exit-Code 0).

  Signiert wird mit signtool.exe aus dem neuesten Windows SDK, SHA-256 und einem Zeitstempel
  nach RFC 3161. Antwortet der Zeitstempeldienst nicht, folgt ein zweiter Versuch, danach wird
  ohne Zeitstempel signiert (Warnung: die Signatur gilt dann nur so lange wie das Zertifikat).

  Geprüft wird mit Get-AuthenticodeSignature, dass jede Datei eine Signatur mit genau diesem
  Zertifikat (Fingerabdruck) trägt. Ein selbst ausgestelltes Zertifikat ist auf anderen PCs
  nicht vertrauenswürdig; der Status lautet dann UnknownError oder NotTrusted, das ist erwartet.

  Gibt den Fingerabdruck des verwendeten Zertifikats zurück (ohne Zertifikat nichts);
  package.yml vergleicht ihn mit dem von packaging\latinum-codesign.cer.

  Das Passwort wird nie ausgegeben. signtool bekommt es auf der Befehlszeile (/p); andere
  Prozesse desselben PCs könnten es für die Dauer des Aufrufs sehen.

.EXAMPLE
  .\packaging\sign.ps1 -Files target\release\fenestra.exe
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string[]]$Files,
    [string]$PropertiesFile = (Join-Path $env:USERPROFILE '.keystores\latinum-codesign.properties'),
    [string]$Description = 'Fenestra',
    [string]$DescriptionUrl = 'https://github.com/axelcypher/fenestra-rdp',
    # Overrides the timestamp server of the certificate configuration.
    [string]$TimestampUrl,
    # Fail instead of signing without a timestamp (releases: the signature must outlive the
    # certificate).
    [switch]$RequireTimestamp
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$defaultTimestamp = 'http://timestamp.digicert.com'
$codeSigningOid = '1.3.6.1.5.5.7.3.3'

function Read-Properties([string]$Path) {
    $values = @{}
    foreach ($line in Get-Content -LiteralPath $Path -Encoding UTF8) {
        $text = $line.Trim()
        if ($text.Length -eq 0 -or $text.StartsWith('#') -or $text.StartsWith('!')) { continue }
        $split = $text.IndexOfAny([char[]]'=:')
        if ($split -lt 1) { continue }
        $values[$text.Substring(0, $split).Trim()] = $text.Substring($split + 1).Trim()
    }
    return $values
}

function Get-SigningConfig {
    if ($env:LATINUM_SIGN_PFX) {
        return @{
            Source    = 'LATINUM_SIGN_PFX'
            Pfx       = $env:LATINUM_SIGN_PFX
            Password  = [string]$env:LATINUM_SIGN_PASSWORD
            Timestamp = $(if ($env:LATINUM_SIGN_TIMESTAMP) { $env:LATINUM_SIGN_TIMESTAMP } else { $defaultTimestamp })
        }
    }

    if ($PropertiesFile -and (Test-Path -LiteralPath $PropertiesFile)) {
        $properties = Read-Properties $PropertiesFile
        if (-not $properties.ContainsKey('pfxFile')) { throw "$PropertiesFile nennt keine Datei (pfxFile)." }
        $pfx = $properties['pfxFile']
        if (-not [IO.Path]::IsPathRooted($pfx)) { $pfx = Join-Path (Split-Path -Parent $PropertiesFile) $pfx }
        return @{
            Source    = $PropertiesFile
            Pfx       = $pfx
            Password  = [string]$properties['pfxPassword']
            Timestamp = $(if ($properties['timestamp']) { $properties['timestamp'] } else { $defaultTimestamp })
        }
    }

    return $null
}

function Find-SignTool {
    $kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
    $versioned = Get-ChildItem -LiteralPath $kits -Directory -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -match '^\d+(\.\d+){3}$' -and (Test-Path (Join-Path $_.FullName 'x64\signtool.exe')) } |
        Sort-Object { [version]$_.Name } -Descending |
        Select-Object -First 1
    if ($versioned) { return (Join-Path $versioned.FullName 'x64\signtool.exe') }
    $plain = Join-Path $kits 'x64\signtool.exe'
    if (Test-Path $plain) { return $plain }
    throw "signtool.exe nicht gefunden (Windows SDK unter $kits)."
}

# Runs signtool without letting stderr abort the script; never prints the arguments (password).
function Invoke-SignTool([string]$Tool, [string[]]$Arguments, [string]$Secret) {
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        $output = & $Tool @Arguments 2>&1 | ForEach-Object {
            if ($_ -is [Management.Automation.ErrorRecord]) { $_.Exception.Message } else { "$_" }
        }
        $code = $LASTEXITCODE
    }
    finally { $ErrorActionPreference = $previous }

    # Empty stderr lines arrive as the bare exception type name.
    $output = @($output | Where-Object { $_ -and $_.Trim() -and $_ -ne 'System.Management.Automation.RemoteException' })
    if ($Secret) { $output = @($output | ForEach-Object { $_.Replace($Secret, '***') }) }
    return @{ Code = $code; Output = $output }
}

$paths = foreach ($file in $Files) {
    if (-not (Test-Path -LiteralPath $file)) { throw "Zu signierende Datei fehlt: $file" }
    (Resolve-Path -LiteralPath $file).Path
}

$config = Get-SigningConfig
if (-not $config) {
    Write-Warning "Kein Code-Signing-Zertifikat (LATINUM_SIGN_PFX oder $PropertiesFile): die Dateien bleiben unsigniert."
    return
}
if (-not (Test-Path -LiteralPath $config.Pfx)) {
    Write-Warning "Das Code-Signing-Zertifikat aus $($config.Source) fehlt ($($config.Pfx)): die Dateien bleiben unsigniert."
    return
}
if ($TimestampUrl) { $config.Timestamp = $TimestampUrl }

# Thumbprint and purpose of the certificate (the key is loaded only for this check and freed again).
$flags = [Security.Cryptography.X509Certificates.X509KeyStorageFlags]::DefaultKeySet
try {
    $certificate = New-Object Security.Cryptography.X509Certificates.X509Certificate2($config.Pfx, $config.Password, $flags)
}
catch {
    throw "Das Zertifikat aus $($config.Source) lässt sich nicht öffnen (Passwort falsch oder Datei beschädigt)."
}
try {
    $thumbprint = $certificate.Thumbprint
    $subject = $certificate.Subject
    $hasKey = $certificate.HasPrivateKey
    $purposes = @($certificate.Extensions | Where-Object { $_ -is [Security.Cryptography.X509Certificates.X509EnhancedKeyUsageExtension] } |
            ForEach-Object { $_.EnhancedKeyUsages } | ForEach-Object { $_.Value })
    $isAuthority = @($certificate.Extensions | Where-Object { $_ -is [Security.Cryptography.X509Certificates.X509BasicConstraintsExtension] -and $_.CertificateAuthority }).Count -gt 0
    $notAfter = $certificate.NotAfter
}
finally { $certificate.Reset() }
if (-not $hasKey) { throw "Das Zertifikat $thumbprint enthält keinen privaten Schlüssel." }
# Users trust it in LocalMachine\Root: it must be good for signing programs and nothing else
# (no CA that could issue certificates for websites, no further purposes).
if ($purposes.Count -ne 1 -or $purposes[0] -ne $codeSigningOid) { throw "Das Zertifikat $thumbprint ist nicht nur für Code-Signing ausgestellt (Zwecke: $($purposes -join ', '))." }
if ($isAuthority) { throw "Das Zertifikat $thumbprint ist ein CA-Zertifikat; signiert wird nur mit einem Zertifikat ohne CA-Recht." }
if ($notAfter -lt (Get-Date)) { throw "Das Zertifikat $thumbprint ist am $($notAfter.ToString('yyyy-MM-dd')) abgelaufen." }

$signtool = Find-SignTool
Write-Host "Signiere mit $subject (Fingerabdruck $thumbprint)"
$base = @('sign', '/fd', 'sha256', '/f', $config.Pfx, '/p', $config.Password, '/d', $Description, '/du', $DescriptionUrl)

foreach ($path in $paths) {
    $name = Split-Path -Leaf $path
    $timestamped = $true
    $result = $null
    for ($attempt = 1; $attempt -le 2; $attempt++) {
        $result = Invoke-SignTool $signtool ($base + @('/tr', $config.Timestamp, '/td', 'sha256', $path)) $config.Password
        if ($result.Code -eq 0) { break }
        Write-Warning "${name}: Signieren mit Zeitstempel fehlgeschlagen (Versuch $attempt): $(($result.Output | Select-Object -Last 1))"
        Start-Sleep -Seconds 3
    }
    if ($result.Code -ne 0) {
        if ($RequireTimestamp) {
            $result.Output | Write-Host
            throw "${name}: Signieren mit Zeitstempel ($($config.Timestamp)) ist zweimal gescheitert (Exit-Code $($result.Code), Ausgabe oben); ohne Zeitstempel wird nicht signiert (-RequireTimestamp)."
        }
        Write-Warning "${name}: Der Zeitstempeldienst $($config.Timestamp) antwortet nicht; signiere ohne Zeitstempel. Die Signatur gilt dann nur, solange das Zertifikat gilt."
        $timestamped = $false
        $result = Invoke-SignTool $signtool ($base + @($path)) $config.Password
        if ($result.Code -ne 0) {
            $result.Output | Write-Host
            throw "${name}: signtool ist fehlgeschlagen (Exit-Code $($result.Code))."
        }
    }

    # signtool verify /pa fails for a self-signed certificate; check the signature itself instead.
    $signature = Get-AuthenticodeSignature -LiteralPath $path
    if (-not $signature.SignerCertificate -or $signature.SignerCertificate.Thumbprint -ne $thumbprint) {
        throw "${name}: keine Signatur mit dem Zertifikat $thumbprint gefunden (Status $($signature.Status))."
    }
    if ($timestamped -and -not $signature.TimeStamperCertificate) {
        throw "${name}: signiert, aber ohne Zeitstempel."
    }
    $stamp = if ($signature.TimeStamperCertificate) { 'mit Zeitstempel' } else { 'ohne Zeitstempel' }
    Write-Host "    ${name}: signiert ($stamp, Status $($signature.Status))"
}

Write-Output $thumbprint
