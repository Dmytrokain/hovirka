# What the places in a crash report from Windows are: packaging\windows\where.ps1 hovirka.pdb 0x1a2f40 0x19c0b8 ...
# hovirka.pdb is in hovirka-windows-symbols.zip of the release whose version the report has.
param([Parameter(Mandatory)][string]$Pdb, [Parameter(Mandatory, ValueFromRemainingArguments)][string[]]$Places)
$ErrorActionPreference = 'Stop'
Add-Type @'
using System; using System.Text; using System.Runtime.InteropServices;
public static class Symbols {
    [DllImport("dbghelp.dll")] static extern uint SymSetOptions(uint o);
    [DllImport("dbghelp.dll", CharSet = CharSet.Ansi)] static extern bool SymInitialize(IntPtr p, string path, bool invade);
    [DllImport("dbghelp.dll", CharSet = CharSet.Ansi)] static extern ulong SymLoadModuleEx(IntPtr p, IntPtr file, string image, string name, ulong at, uint size, IntPtr data, uint flags);
    [DllImport("dbghelp.dll")] static extern bool SymFromAddr(IntPtr p, ulong at, out ulong off, IntPtr info);
    const ulong Base = 0x10000000;
    static IntPtr me = new IntPtr(1);
    public static void Load(string pdb) {
        SymSetOptions(2); // readable names
        if (!SymInitialize(me, null, false) || SymLoadModuleEx(me, IntPtr.Zero, pdb, null, Base, 0x10000000, IntPtr.Zero, 0) == 0) throw new Exception("Can't read " + pdb);
    }
    public static string Name(ulong place) {
        IntPtr info = Marshal.AllocHGlobal(88 + 2000);
        for (int i = 0; i < 88; i += 4) Marshal.WriteInt32(info, i, 0);
        Marshal.WriteInt32(info, 0, 88); Marshal.WriteInt32(info, 80, 2000);
        ulong off; bool found = SymFromAddr(me, Base + place, out off, info);
        string name = found ? Marshal.PtrToStringAnsi(new IntPtr(info.ToInt64() + 84)) : "?";
        Marshal.FreeHGlobal(info);
        return name;
    }
}
'@
[Symbols]::Load((Resolve-Path $Pdb).Path)
foreach ($p in $Places) {
    $n = [Convert]::ToUInt64(($p -replace '^.*0x', ''), 16)
    # What is kept is where a call returns to, just after it.
    '{0}  {1}' -f $p, [Symbols]::Name($n - 1)
}
