param($out)
$ErrorActionPreference='Continue'
function say($s){ Add-Content -Path $out -Value $s }
say "admin: $(([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole('Administrators'))"
try {
  Add-Type -AssemblyName System.Runtime.WindowsRuntime
  $null=[Windows.ApplicationModel.Store.Preview.InstallControl.AppInstallManager,Windows.ApplicationModel.Store.Preview,ContentType=WindowsRuntime]
  $m=New-Object Windows.ApplicationModel.Store.Preview.InstallControl.AppInstallManager
  say "made. items: $($m.AppInstallItems.Count)"
  if ($out -like '*admin*') {
    $as=([System.WindowsRuntimeSystemExtensions].GetMethods()|?{$_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'})[0]
    $op=$m.SearchForAllUpdatesAsync()
    $t=$as.MakeGenericMethod([System.Collections.Generic.IReadOnlyList[Windows.ApplicationModel.Store.Preview.InstallControl.AppInstallItem]]).Invoke($null,@($op))
    $null=$t.Wait(60000); say "found: $($t.Result.Count)"
  }
  for($i=0;$i -lt 45;$i++){
    $l=@($m.AppInstallItems|select -First 6|%{ $s=$_.GetCurrentStatus(); "$($_.PackageFamilyName.Split('_')[0]) $($_.InstallType) $($s.InstallState) $($s.PercentComplete) $($s.BytesDownloaded)/$($s.DownloadSizeInBytes)" })
    say "$i n=$($m.AppInstallItems.Count) $($l -join ' | ')"; Start-Sleep 2
  }
} catch { say "ERR $_" }
