$ErrorActionPreference = 'Stop'

Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Diagnostics;
using System.Runtime.InteropServices;

public static class KajeWordJob {
    [StructLayout(LayoutKind.Sequential)]
    private struct BasicLimits {
        public long PerProcessUserTimeLimit;
        public long PerJobUserTimeLimit;
        public uint LimitFlags;
        public UIntPtr MinimumWorkingSetSize;
        public UIntPtr MaximumWorkingSetSize;
        public uint ActiveProcessLimit;
        public UIntPtr Affinity;
        public uint PriorityClass;
        public uint SchedulingClass;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct Counters {
        public ulong ReadOperationCount;
        public ulong WriteOperationCount;
        public ulong OtherOperationCount;
        public ulong ReadTransferCount;
        public ulong WriteTransferCount;
        public ulong OtherTransferCount;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct ExtendedLimits {
        public BasicLimits BasicLimitInformation;
        public Counters IoInfo;
        public UIntPtr ProcessMemoryLimit;
        public UIntPtr JobMemoryLimit;
        public UIntPtr PeakProcessMemoryUsed;
        public UIntPtr PeakJobMemoryUsed;
    }

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern IntPtr CreateJobObject(IntPtr attributes, string name);

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool SetInformationJobObject(
        IntPtr job, int infoClass, ref ExtendedLimits info, uint length);

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool AssignProcessToJobObject(IntPtr job, IntPtr process);

    [DllImport("kernel32.dll", SetLastError = true)]
    public static extern bool CloseHandle(IntPtr handle);

    [DllImport("user32.dll", SetLastError = true)]
    private static extern uint GetWindowThreadProcessId(IntPtr window, out int processId);

    public static int ProcessId(IntPtr window) {
        int processId;
        if (GetWindowThreadProcessId(window, out processId) == 0)
            throw new Win32Exception();
        return processId;
    }

    public static IntPtr Track(int processId) {
        using (Process process = Process.GetProcessById(processId)) {
            if (!String.Equals(process.ProcessName, "WINWORD", StringComparison.OrdinalIgnoreCase))
                throw new InvalidOperationException("Unexpected Word window owner.");

            IntPtr job = CreateJobObject(IntPtr.Zero, null);
            if (job == IntPtr.Zero)
                throw new Win32Exception();
            try {
                const int JobObjectExtendedLimitInformation = 9;
                const uint JobObjectLimitKillOnJobClose = 0x2000;
                var limits = new ExtendedLimits();
                limits.BasicLimitInformation.LimitFlags = JobObjectLimitKillOnJobClose;
                if (!SetInformationJobObject(job, JobObjectExtendedLimitInformation, ref limits,
                    (uint)Marshal.SizeOf(typeof(ExtendedLimits))))
                    throw new Win32Exception();
                if (!AssignProcessToJobObject(job, process.Handle))
                    throw new Win32Exception();
                return job;
            } catch {
                CloseHandle(job);
                throw;
            }
        }
    }
}
'@

$priorWordIds = @(Get-Process -Name WINWORD -ErrorAction SilentlyContinue | ForEach-Object { $_.Id })
$word = $documents = $document = $scratch = $null
$job = [IntPtr]::Zero
$ownsWord = $false
$missing = [Type]::Missing
try {
    $word = New-Object -ComObject Word.Application
    $ownsWord = $true
    $word.Visible = $false
    $word.DisplayAlerts = 0
    $word.AutomationSecurity = 3
    $documents = $word.Documents

    $windowHandle = 0
    try {
        $windowHandle = $word.GetType().InvokeMember(
            'Hwnd', [Reflection.BindingFlags]::GetProperty, $null, $word, $null)
    } catch [System.Management.Automation.MethodInvocationException] {
        # Word surumunde Application.Hwnd yoksa belgede belgelenmis Window.Hwnd kullanilir.
    }
    if (!$windowHandle) {
        $scratch = $documents.Add($missing, $false, 0, $false)
        $windowHandle = $scratch.Windows.Item(1).Hwnd
    }
    $wordId = [KajeWordJob]::ProcessId([IntPtr][int]$windowHandle)
    if ($wordId -in $priorWordIds) {
        $ownsWord = $false
        throw 'Word returned an existing session.'
    }
    $job = [KajeWordJob]::Track($wordId)
    if ($null -ne $scratch) {
        $scratch.Close(0)
        [void][Runtime.InteropServices.Marshal]::ReleaseComObject($scratch)
        $scratch = $null
    }

    $document = $documents.Open(
        $env:KAJE_WORD_SOURCE, $false, $true, $false,
        $missing, $missing, $false, $missing, $missing, $missing, $missing, $false)
    $document.SaveAs2($env:KAJE_WORD_DEST, 16, $false, $missing, $false)
} finally {
    try {
        if ($null -ne $document) {
            $document.Close(0)
        }
    } finally {
        try {
            if ($ownsWord) {
                $word.Quit(0)
            }
        } finally {
            try {
                foreach ($object in @($document, $scratch, $documents, $word)) {
                    if ($null -ne $object) {
                        [void][Runtime.InteropServices.Marshal]::ReleaseComObject($object)
                    }
                }
            } finally {
                if ($job -ne [IntPtr]::Zero) {
                    [void][KajeWordJob]::CloseHandle($job)
                }
            }
        }
    }
}
