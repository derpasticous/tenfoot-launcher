# Starts a Store (UWP) app by its AppUserModelID through the system's
# activation interface, which works without Explorer (plan §4.5).
# Usage: launch-uwp.ps1 Microsoft.WindowsCalculator_8wekyb3d8bbwe!App
param([Parameter(Mandatory = $true)][string]$AppUserModelId)

$source = @'
using System;
using System.Runtime.InteropServices;

[ComImport, Guid("2e941141-7f97-4756-ba1d-9decde894a3d"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IApplicationActivationManager {
    [PreserveSig] int ActivateApplication([MarshalAs(UnmanagedType.LPWStr)] string appUserModelId,
        [MarshalAs(UnmanagedType.LPWStr)] string arguments, int options, out uint processId);
    [PreserveSig] int ActivateForFile(string appUserModelId, IntPtr itemArray, string verb, out uint processId);
    [PreserveSig] int ActivateForProtocol(string appUserModelId, IntPtr itemArray, out uint processId);
}

[ComImport, Guid("45BA127D-10A8-46EA-8AB7-56EA9078943C")]
class ApplicationActivationManager { }

public static class Phase0Uwp {
    public static uint Activate(string id) {
        var manager = (IApplicationActivationManager)new ApplicationActivationManager();
        uint pid;
        int hr = manager.ActivateApplication(id, null, 0, out pid);
        if (hr != 0) { throw new COMException("ActivateApplication failed", hr); }
        return pid;
    }
}
'@

try {
    Add-Type -TypeDefinition $source -Language CSharp -ErrorAction Stop
    $processId = [Phase0Uwp]::Activate($AppUserModelId)
    Write-Host "Started $AppUserModelId as process $processId"
} catch {
    Write-Host "Could not start $AppUserModelId : $($_.Exception.Message)" -ForegroundColor Yellow
    exit 1
}
