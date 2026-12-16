# Spike 0.11: fills the screen with a question and big buttons, and waits for an answer: arrows and Enter, a number
# key, or a click. The exit code is 11 for the first button, 12 for the second...; 10 for Esc or no answer in -Seconds.
# -Save adds "clip,answer" to a file. -Picture saves what it looks like, off the screen.
param([string]$Title = 'Video test', [string]$Text = '', [string]$Choices = 'Start', [int]$Seconds = 1200, [string]$Clip = '', [string]$Save = '', [string]$Picture = '')
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$screen = if ($Picture) { New-Object Drawing.Rectangle -9000, -9000, 528, 297 } else { [Windows.Forms.Screen]::PrimaryScreen.Bounds }
$h = $screen.Height; $w = $screen.Width
function Get-Font([double]$part, [string]$style) { New-Object Drawing.Font 'Segoe UI', ([float]($h * $part)), $style, 'Pixel' }
$f = New-Object Windows.Forms.Form -Property @{ FormBorderStyle = 'None'; BackColor = 'Black'; ForeColor = 'White'; KeyPreview = $true; TopMost = -not $Picture; ShowInTaskbar = -not $Picture; StartPosition = 'Manual'; Bounds = $screen }
$f.Controls.Add((New-Object Windows.Forms.Label -Property @{ Text = $Title; Bounds = (New-Object Drawing.Rectangle 0, ([int]($h * 0.08)), $w, ([int]($h * 0.16))); TextAlign = 'MiddleCenter'; Font = (Get-Font 0.09 'Bold') }))
$f.Controls.Add((New-Object Windows.Forms.Label -Property @{ Text = $Text.Replace('|', "`r`n"); Bounds = (New-Object Drawing.Rectangle 0, ([int]($h * 0.26)), $w, ([int]($h * 0.22))); TextAlign = 'TopCenter'; Font = (Get-Font 0.042 'Regular') }))
$script:code = 10
$names = $Choices.Split('|'); $n = 0
foreach ($name in $names) {
    $b = New-Object Windows.Forms.Button -Property @{ Text = $(if ($names.Count -gt 1) { "$($n + 1)   $name" } else { $name }); Tag = 11 + $n; TabIndex = $n; FlatStyle = 'Flat'; BackColor = 'Black'; Font = (Get-Font 0.05 'Bold')
        Bounds = (New-Object Drawing.Rectangle ([int]($w * 0.2)), ([int]($h * (0.5 + 0.14 * $n))), ([int]($w * 0.6)), ([int]($h * 0.115))) }
    $b.FlatAppearance.BorderColor = 'Gray'; $b.FlatAppearance.BorderSize = 3
    $b.Add_GotFocus({ $this.BackColor = 'White'; $this.ForeColor = 'Black' }); $b.Add_LostFocus({ $this.BackColor = 'Black'; $this.ForeColor = 'White' })
    $b.Add_Click({ $script:code = $this.Tag; $f.Close() })
    $f.Controls.Add($b); $n++
}
$f.Add_KeyDown({
    $k = [int]$_.KeyCode; $i = if ($k -ge 97) { $k - 96 } else { $k - 48 }   # number row or number pad
    if ($_.KeyCode -eq 'Escape') { $f.Close() } elseif ($names.Count -gt 1 -and $i -ge 1 -and $i -le $names.Count) { $script:code = 10 + $i; $f.Close() }
})
if ($Picture) {
    $f.Show(); $f.Controls[2].BackColor = 'White'; $f.Controls[2].ForeColor = 'Black'; [Windows.Forms.Application]::DoEvents()
    $bmp = New-Object Drawing.Bitmap $f.Width, $f.Height
    $f.DrawToBitmap($bmp, (New-Object Drawing.Rectangle 0, 0, $f.Width, $f.Height)); $bmp.Save($Picture); exit 0
}
$timer = New-Object Windows.Forms.Timer -Property @{ Interval = $Seconds * 1000 }
$timer.Add_Tick({ $f.Close() }); $timer.Start()
$f.Add_Shown({ $f.Activate() })
[void]$f.ShowDialog()
if ($Save) { "$Clip,$(if ($script:code -gt 10) { $names[$script:code - 11] } else { 'no answer' })" | Add-Content -LiteralPath $Save }
exit $script:code
