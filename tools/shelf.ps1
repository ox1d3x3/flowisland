# A window to drag a file from and to drop files on, for shelf.py.
param($File, $Got)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$f = New-Object Windows.Forms.Form -Property @{ Text = 'FlowIsland shelf test'; StartPosition = 'Manual'; Location = '40,420'; Size = '260,200'; TopMost = $true; AllowDrop = $true }
$f.Add_MouseDown({
  $d = New-Object Windows.Forms.DataObject
  $c = New-Object Collections.Specialized.StringCollection
  [void]$c.Add($File); $d.SetFileDropList($c)
  [void]$f.DoDragDrop($d, 'Copy,Move,Link')
})
$f.Add_DragEnter({ $_.Effect = 'Copy' })
$f.Add_DragDrop({ $_.Data.GetFileDropList() | Set-Content $Got -Encoding utf8 })
[void]$f.ShowDialog()
