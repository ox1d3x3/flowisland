$ErrorActionPreference='Continue'
[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType=WindowsRuntime] | Out-Null
[Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom, ContentType=WindowsRuntime] | Out-Null
$x = New-Object Windows.Data.Xml.Dom.XmlDocument
$x.LoadXml("<toast><visual><binding template='ToastGeneric'><text>Test $($args[0])</text><text>hello</text></binding></visual></toast>")
$id='{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'
$n=[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($id)
"notifier setting: $($n.Setting)"
$n.Show([Windows.UI.Notifications.ToastNotification]::new($x))
