# VelocityRL Safe - remove everything the upstream VelocityRL build may have changed on this machine.
#
# The safe build never installs certificates, never edits the hosts file and never touches proxy or
# revocation settings. Upstream builds did all of that; this script undoes it. It runs elevated from the
# NSIS installer (after install and before uninstall) and is safe to run any number of times.

$ErrorActionPreference = 'SilentlyContinue'
$log = Join-Path $env:TEMP 'velocityrl-safe-cleanup.log'
function Log([string]$m) { Add-Content -Path $log -Value ("{0:u} {1}" -f (Get-Date), $m) }
Log 'cleanup start'

# 1. Certificates: the upstream root CA, its leaf certificates (some were imported straight into Root),
#    and every historical thumbprint shipped by upstream installers.
$thumbprints = @(
    '05969B177719D7613DBED10B7FBE4A0DD846EB7A', '0A5340B975F5AD3E8B7B9382C9CF8B37BAAF7EC8',
    '0DBB5FBF9A1E635A2414AE14BAEF375D25755BFB', '11B5D05A6588541C1E0A61604A9B47FFDEA48BB9',
    '1D4DA3995F3CF0905932A3678C4029E610784EF8', '27CA3897FA2D10AD2C46322B02CAC675837F4124',
    '290193877074751336AECEE8554F0D065F8F11CE', '38A28A81A89A71CA078369073BD2F0597422983C',
    '3AF665291A560DFE85D68950AF29FA588B567ACE', '9DB9369DF51127837DC086DBA047B8DBB4A626D3',
    'A3B9C9546F22BC05C21BBF427ED966EF2FE0F211', 'C6FF88B7B1038B88B89FCDC92422C6397860CFAD',
    'CFFF312D754F62344E30E11D128CDB1F35CF8FC8', 'D72697D198B00B3BCE548128FED708B121D87616',
    'E3BD3E2AFB6D30FC8B6DC87752CA68E73A648E76', 'E3C359312EBA48054374FDFAEDF03108C9D64FD4',
    'FFB086A4E5D17B08ABD81BD496874BFCA7928D23'
)
$stores = @('Cert:\LocalMachine\Root', 'Cert:\LocalMachine\CA', 'Cert:\CurrentUser\Root', 'Cert:\CurrentUser\CA')
foreach ($store in $stores) {
    Get-ChildItem $store | Where-Object {
        ($thumbprints -contains $_.Thumbprint) -or
        ($_.Subject -match 'CN=VelocityRL') -or
        ($_.Issuer -match 'CN=VelocityRL') -or
        ($_.Subject -match 'mitmproxy')
    } | ForEach-Object {
        Log "removing cert $($_.Thumbprint) [$($_.Subject)] from $store"
        Remove-Item -Path $_.PSPath -Force
    }
}
# CRLs published by upstream into the CA/Root stores
foreach ($scope in @('', '-user')) {
    foreach ($s in @('Root', 'CA')) {
        $cuArgs = @()
        if ($scope) { $cuArgs += $scope }
        $cuArgs += @('-f', '-delstore', $s, 'VelocityRL')
        & certutil.exe @cuArgs | Out-Null
    }
}

# 2. Certificate bundles upstream appended its CA to (OpenSSL / curl inside the game) and CAPATH files.
$bundles = @("$env:SystemRoot\cert.pem", "$env:ProgramFiles\Common Files\SSL\cert.pem")
foreach ($b in $bundles) {
    if (Test-Path -LiteralPath $b) {
        $raw = Get-Content -LiteralPath $b -Raw
        if ($raw -match '# VelocityRL CA') {
            $clean = [regex]::Replace($raw, '(?s)\r?\n?# VelocityRL CA[\s\S]*\z', '')
            if ($clean.Trim().Length -eq 0) { Remove-Item -LiteralPath $b -Force } else { Set-Content -LiteralPath $b -Value $clean -NoNewline -Encoding ascii }
            Log "removed VelocityRL CA from $b"
        }
    }
}
foreach ($dir in @("$env:SystemRoot\certs", "$env:ProgramFiles\Common Files\SSL\certs")) {
    if (Test-Path -LiteralPath $dir) {
        Get-ChildItem -LiteralPath $dir -File | ForEach-Object {
            try {
                $c = [System.Security.Cryptography.X509Certificates.X509Certificate2]::new($_.FullName)
                if ($c.Subject -match 'CN=VelocityRL' -or $c.Issuer -match 'CN=VelocityRL') {
                    Log "removing CAPATH file $($_.FullName)"
                    Remove-Item -LiteralPath $_.FullName -Force
                }
            } catch {}
        }
    }
}

# 3. hosts file: drop the redirections upstream added.
$hosts = "$env:SystemRoot\System32\drivers\etc\hosts"
$markers = @('config.psynet.gg', 'api.rlpp.psynet.gg', 'ws.rlpp.psynet.gg', 'api.epicgames.dev', 'rlpp.psynet.gg')
if (Test-Path -LiteralPath $hosts) {
    $lines = Get-Content -LiteralPath $hosts
    $kept = $lines | Where-Object { $l = $_; -not ($markers | Where-Object { $l -match [regex]::Escape($_) }) }
    if ($kept.Count -ne $lines.Count) {
        Set-Content -LiteralPath $hosts -Value $kept -Encoding ascii
        Log "removed $($lines.Count - $kept.Count) hosts line(s)"
        ipconfig /flushdns | Out-Null
    }
}

# 4. Proxy auto-config pointing at the upstream local proxy.
$inet = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Internet Settings'
$pac = (Get-ItemProperty -Path $inet -Name AutoConfigURL).AutoConfigURL
if ($pac -and $pac -match '^http://127\.0\.0\.1:\d+/proxy\.pac$') {
    Remove-ItemProperty -Path $inet -Name AutoConfigURL
    Log "removed PAC $pac"
}

# 5. Certificate revocation checks upstream switched off (Windows default: on).
foreach ($k in @('HKCU:\Software\Microsoft\Windows\CurrentVersion\Internet Settings',
                 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Internet Settings',
                 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Internet Settings')) {
    if ((Get-ItemProperty -Path $k -Name CertificateRevocation).CertificateRevocation -eq 0) {
        Set-ItemProperty -Path $k -Name CertificateRevocation -Value 1 -Type DWord
        Log "re-enabled revocation in $k"
    }
}
Get-ChildItem 'Registry::HKEY_USERS' | ForEach-Object {
    $k = "Registry::$($_.Name)\Software\Microsoft\Windows\CurrentVersion\Internet Settings"
    if ((Get-ItemProperty -Path $k -Name CertificateRevocation).CertificateRevocation -eq 0) {
        Set-ItemProperty -Path $k -Name CertificateRevocation -Value 1 -Type DWord
        Log "re-enabled revocation in $k"
    }
}
# Policy values upstream created; Windows has none of them by default.
foreach ($k in @('HKCU:\SOFTWARE\Policies\Microsoft\Windows\CurrentVersion\Internet Settings',
                 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\CurrentVersion\Internet Settings')) {
    if ((Get-ItemProperty -Path $k -Name CertificateRevocation).CertificateRevocation -eq 0) {
        Remove-ItemProperty -Path $k -Name CertificateRevocation
        Log "removed revocation policy in $k"
    }
}
$pol = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\CurrentVersion\Internet Settings'
if ((Get-ItemProperty -Path $pol -Name Security_HKLM_only).Security_HKLM_only -eq 1) {
    Remove-ItemProperty -Path $pol -Name Security_HKLM_only
    Log 'removed Security_HKLM_only policy'
}

# 6. Upstream "launch on startup" task (runs the upstream exe elevated at every logon).
& schtasks.exe /Query /TN 'VelocityRL' 2>$null | Out-Null
if ($LASTEXITCODE -eq 0) {
    & schtasks.exe /Delete /TN 'VelocityRL' /F | Out-Null
    Log 'removed upstream startup task VelocityRL'
}

# 7. Leftover upstream proxy processes.
Get-Process -Name 'psynet_proxy', 'velocityrl_proxy' | Stop-Process -Force

Log 'cleanup done'
exit 0
