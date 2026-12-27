$ErrorActionPreference = "Stop"
$build = cargo test -p nsh-purchases --test windows_packaged --no-run --message-format=json
if ($LASTEXITCODE -ne 0) { throw "the test did not build" }
$exe = $build | ForEach-Object { $_ | ConvertFrom-Json } |
  Where-Object { $_.reason -eq "compiler-artifact" -and $_.target.name -eq "windows_packaged" } |
  ForEach-Object { $_.executable }
if (-not $exe) { throw "no test executable" }

$root = Join-Path $env:RUNNER_TEMP "packaged"
New-Item -ItemType Directory -Force $root | Out-Null
Copy-Item $exe (Join-Path $root "windows_packaged.exe")

Add-Type -AssemblyName System.Drawing
$logo = New-Object System.Drawing.Bitmap 150, 150
$logo.Save((Join-Path $root "logo.png"), [System.Drawing.Imaging.ImageFormat]::Png)
$logo.Dispose()

$arch = if ($env:PROCESSOR_ARCHITECTURE -eq "ARM64") { "arm64" } else { "x64" }
@"
<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
  xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
  xmlns:uap5="http://schemas.microsoft.com/appx/manifest/uap/windows10/5"
  xmlns:desktop4="http://schemas.microsoft.com/appx/manifest/desktop/windows10/4"
  xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
  IgnorableNamespaces="uap uap5 desktop4 rescap">
  <Identity Name="dev.supernsh.purchases.test" Publisher="CN=nsh-purchases" Version="1.0.0.0" ProcessorArchitecture="$arch" />
  <Properties>
    <DisplayName>nsh-purchases test</DisplayName>
    <PublisherDisplayName>nsh-purchases</PublisherDisplayName>
    <Logo>logo.png</Logo>
  </Properties>
  <Dependencies>
    <TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.17763.0" MaxVersionTested="10.0.26100.0" />
  </Dependencies>
  <Resources>
    <Resource Language="en-us" />
  </Resources>
  <Applications>
    <Application Id="App" Executable="windows_packaged.exe" EntryPoint="Windows.FullTrustApplication" desktop4:SupportsMultipleInstances="true">
      <uap:VisualElements DisplayName="nsh-purchases test" Description="nsh-purchases test"
        BackgroundColor="transparent" Square150x150Logo="logo.png" Square44x44Logo="logo.png" />
      <Extensions>
        <uap5:Extension Category="windows.appExecutionAlias">
          <uap5:AppExecutionAlias desktop4:Subsystem="console">
            <uap5:ExecutionAlias Alias="nsh-purchases-test.exe" />
          </uap5:AppExecutionAlias>
        </uap5:Extension>
      </Extensions>
    </Application>
  </Applications>
  <Capabilities>
    <rescap:Capability Name="runFullTrust" />
  </Capabilities>
</Package>
"@ | Set-Content -Encoding utf8 (Join-Path $root "AppxManifest.xml")

reg add "HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock" /t REG_DWORD /f /v AllowDevelopmentWithoutDevLicense /d 1 | Out-Null
Add-AppxPackage -Register (Join-Path $root "AppxManifest.xml")
$alias = Join-Path $env:LOCALAPPDATA "Microsoft\WindowsApps\nsh-purchases-test.exe"
$out = & $alias --ignored --nocapture 2>&1 | Out-String
$code = $LASTEXITCODE
Write-Host $out
Get-AppxPackage dev.supernsh.purchases.test | Remove-AppxPackage
if ($code -ne 0 -or $out -notmatch "1 passed") { throw "the packaged test failed (exit $code)" }
