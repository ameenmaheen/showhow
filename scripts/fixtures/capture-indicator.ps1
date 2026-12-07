param([switch]$Maximized, [switch]$NoOverlap, [switch]$KeepRunning, [switch]$CrossEdge)
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
$form = [Windows.Forms.Form]::new()
$form.Text = 'ShowHow synthetic indicator isolation target'
$form.FormBorderStyle = 'Sizable'
$form.BackColor = [Drawing.Color]::FromArgb(13, 167, 219)
$form.StartPosition = 'Manual'
$work = [Windows.Forms.Screen]::PrimaryScreen.WorkingArea
$top = if ($NoOverlap) { $work.Top + 100 } else { $work.Top }
$left = $work.Right - 640
if ($CrossEdge) { $left += 80 }
$form.SetBounds($left, $top, 640, 400)
if (!$KeepRunning) {
    $timer = [Windows.Forms.Timer]::new()
    $timer.Interval = 18000
    $timer.Add_Tick({ $form.Close() })
    $timer.Start()
}
if ($Maximized) { $form.WindowState = 'Maximized' }
$form.Add_Shown({ $form.Activate() })
try { [void]$form.ShowDialog() } finally { $form.Dispose() }
