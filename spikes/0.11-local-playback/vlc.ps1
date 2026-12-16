# Spike 0.11: plays one clip in VLC, as a second opinion on mpv. VLC writes its own log (late and dropped
# pictures); the last line is the running time and processor use. Let it run once first: antivirus scans new files.
param([string]$Vlc,[string]$Clip,[string]$Label,[string]$Log,[int]$Seconds=20,[string]$More='',[switch]$Sound)
$a = @('-I','dummy','--dummy-quiet','--ignore-config','--no-one-instance','--fullscreen',$(if ($Sound) { '--audio' } else { '--no-audio' }),'--no-video-title-show','--no-qt-privacy-ask',"--run-time=$Seconds",'--play-and-exit',
  '--sub-source=marq',"--marq-marquee=`"$Label`"",'--marq-size=48','--marq-position=5','--file-logging','--log-verbose=2',"--logfile=`"$Log`"")
if ($More) { $a += $More.Split(' ') }
$p = Start-Process $Vlc -ArgumentList ($a + "`"$Clip`"" + 'vlc://quit') -PassThru; $null = $p.Handle
if (-not $p.WaitForExit(($Seconds*3+20)*1000)) { $p.Kill(); $p.WaitForExit(); 'had to stop it' | Add-Content $Log }
$t = ($p.ExitTime-$p.StartTime).TotalSeconds
"TENFOOT $Label ran $([math]::Round($t,1)) s, processor $([math]::Round(100*$p.TotalProcessorTime.TotalSeconds/$t/[Environment]::ProcessorCount,1)) %, exit $($p.ExitCode)" | Add-Content $Log
