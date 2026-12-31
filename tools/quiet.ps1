Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
[ComImport, Guid("6bff4732-81ec-4ffb-ae67-b6c1bc29631f"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IQ { [return: MarshalAs(UnmanagedType.LPWStr)] string Get(); void Set([MarshalAs(UnmanagedType.LPWStr)] string s); }
public static class Q {
  [DllImport("ntdll.dll")] static extern int NtQueryWnfStateData(ref ulong n, IntPtr t, IntPtr s, out uint stamp, byte[] b, ref uint size);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr p, IntPtr a, string c, string t);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n);
  public static string Get() { try { return Make().Get(); } catch (Exception e) { return "ERR " + e.Message; } }
  public static string Set(string s) { try { Make().Set(s); return "ok"; } catch (Exception e) { return "ERR " + e.Message; } }
  public static IQ Make() { return (IQ)Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("f53321fa-34f8-4b7f-b9a3-361877cb94cf"))); }
  public static string Wnf() { ulong n = 0x0D83063EA3BF1C75; uint st, sz = 4; var b = new byte[4]; int r = NtQueryWnfStateData(ref n, IntPtr.Zero, IntPtr.Zero, out st, b, ref sz); return r.ToString("x") + ":" + b[0]; }
  public static string Banner() { IntPtr h = IntPtr.Zero; string o = ""; while ((h = FindWindowExW(IntPtr.Zero, h, null, null)) != IntPtr.Zero) { int c; DwmGetWindowAttribute(h, 14, out c, 4); var sb = new System.Text.StringBuilder(99); GetWindowTextW(h, sb, 99); if (IsWindowVisible(h) && c == 0) o += "[" + sb + "]"; } return o; }
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, System.Text.StringBuilder s, int n);
}
'@
[Environment]::OSVersion.VersionString
$id = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'
$null = [Windows.UI.Notifications.ToastNotificationManager,Windows.UI.Notifications,ContentType=WindowsRuntime]
$null = [Windows.Data.Xml.Dom.XmlDocument,Windows.Data.Xml.Dom,ContentType=WindowsRuntime]
$null = [Windows.UI.Notifications.Management.UserNotificationListener,Windows.UI.Notifications.Management,ContentType=WindowsRuntime]
function toast($t) {
  $base = [Q]::Banner() -split '(?<=\])'
  $x = New-Object Windows.Data.Xml.Dom.XmlDocument
  $x.LoadXml("<toast><visual><binding template='ToastGeneric'><text>$t</text></binding></visual></toast>")
  $n = [Windows.UI.Notifications.ToastNotification]::new($x)
  $m = [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($id)
  try { $m.Show($n) } catch { "show: $_" }
  $seen = @(); 1..14 | % { Start-Sleep -m 250; $seen += [Q]::Banner() }
  $seen = $seen | % { $_ -split '(?<=\])' } | ? { $_ -and $_ -notin $base }
  $h = 0; try { $h = [Windows.UI.Notifications.ToastNotificationManager]::History.GetHistory($id).Count } catch {}
  "$t -> setting $($m.Setting), kept in centre $h, windows: $(($seen | sort -Unique) -join ' / ')"
}
try {
  "now: $([Q]::Get()) wnf $([Q]::Wnf())"
  toast 'first'
  foreach ($p in 'Microsoft.QuietHoursProfile.PriorityOnly','Microsoft.QuietHoursProfile.AlarmsOnly','Microsoft.QuietHoursProfile.Unrestricted') {
    "set: $([Q]::Set($p))"
    Start-Sleep 1
    "after $p : $([Q]::Get()) wnf $([Q]::Wnf())"
    toast $p.Split('.')[2]
  }
} catch { "ERR $_" }
$k = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\$id"
if (!(Test-Path -LiteralPath $k)) { $null = New-Item -Path $k -Force; 'made the key' }
Set-ItemProperty -LiteralPath $k -Name ShowBanner -Type DWord -Value 0; toast 'nobanner'
Remove-ItemProperty -LiteralPath $k -Name ShowBanner; toast 'banner again'
"listener: $([Windows.UI.Notifications.Management.UserNotificationListener]::Current.GetAccessStatus())"
Get-ChildItem 'HKCU:\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\userNotificationListener' -Recurse -EA SilentlyContinue | % { "$($_.Name): $($_.GetValue('Value'))" }
Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\userNotificationListener' -EA SilentlyContinue | % { "own: $($_.Value)" }
Get-ItemProperty 'HKLM:\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\userNotificationListener' -EA SilentlyContinue | % { "machine: $($_.Value)" }
Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings' | fl | Out-String
