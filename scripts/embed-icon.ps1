param(
    [Parameter(Mandatory = $true)]
    [string]$ExePath,
    [Parameter(Mandatory = $true)]
    [string]$IcoPath
)

$ErrorActionPreference = "Stop"

$code = @"
using System;
using System.IO;
using System.Runtime.InteropServices;

public static class PeIconEmbedder {
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern IntPtr BeginUpdateResourceW(string pFileName, bool bDeleteExistingResources);

    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool UpdateResourceW(IntPtr hUpdate, IntPtr lpType, IntPtr lpName, ushort wLanguage, byte[] lpData, uint cbData);

    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool EndUpdateResourceW(IntPtr hUpdate, bool fDiscard);

    public static void Embed(string exePath, string icoPath) {
        byte[] ico = File.ReadAllBytes(icoPath);
        if (ico.Length < 6) throw new Exception("Invalid ICO file");
        ushort count = BitConverter.ToUInt16(ico, 4);
        if (count == 0) throw new Exception("ICO contains no images");

        IntPtr hUpdate = BeginUpdateResourceW(exePath, false);
        if (hUpdate == IntPtr.Zero) {
            throw new Exception("BeginUpdateResourceW failed: " + Marshal.GetLastWin32Error());
        }

        try {
            // Build GRPICONDIR (6 bytes header + 14 bytes per GRPICONDIRENTRY)
            using (var grp = new MemoryStream())
            using (var bw = new BinaryWriter(grp)) {
                bw.Write((ushort)0);     // reserved
                bw.Write((ushort)1);     // type = ICON
                bw.Write(count);

                for (ushort i = 0; i < count; i++) {
                    int entryOffset = 6 + i * 16;
                    byte width = ico[entryOffset + 0];
                    byte height = ico[entryOffset + 1];
                    byte colorCount = ico[entryOffset + 2];
                    byte reserved = ico[entryOffset + 3];
                    ushort planes = BitConverter.ToUInt16(ico, entryOffset + 4);
                    ushort bitCount = BitConverter.ToUInt16(ico, entryOffset + 6);
                    uint bytesInRes = BitConverter.ToUInt32(ico, entryOffset + 8);
                    uint imageOffset = BitConverter.ToUInt32(ico, entryOffset + 12);

                    byte[] imgBytes = new byte[bytesInRes];
                    Array.Copy(ico, imageOffset, imgBytes, 0, bytesInRes);

                    ushort iconId = (ushort)(i + 1);
                    // RT_ICON = 3
                    if (!UpdateResourceW(hUpdate, new IntPtr(3), new IntPtr(iconId), 1033, imgBytes, bytesInRes)) {
                        throw new Exception("UpdateResourceW(RT_ICON) failed: " + Marshal.GetLastWin32Error());
                    }

                    bw.Write(width);
                    bw.Write(height);
                    bw.Write(colorCount);
                    bw.Write(reserved);
                    bw.Write(planes);
                    bw.Write(bitCount);
                    bw.Write(bytesInRes);
                    bw.Write(iconId);
                }

                bw.Flush();
                byte[] grpBytes = grp.ToArray();
                // RT_GROUP_ICON = 14
                if (!UpdateResourceW(hUpdate, new IntPtr(14), new IntPtr(1), 1033, grpBytes, (uint)grpBytes.Length)) {
                    throw new Exception("UpdateResourceW(RT_GROUP_ICON) failed: " + Marshal.GetLastWin32Error());
                }
            }

            if (!EndUpdateResourceW(hUpdate, false)) {
                throw new Exception("EndUpdateResourceW failed: " + Marshal.GetLastWin32Error());
            }
        } catch {
            EndUpdateResourceW(hUpdate, true);
            throw;
        }
    }
}
"@

if (-not ("PeIconEmbedder" -as [type])) {
    Add-Type -TypeDefinition $code
}

$resolvedExe = (Resolve-Path $ExePath).Path
$resolvedIco = (Resolve-Path $IcoPath).Path
[PeIconEmbedder]::Embed($resolvedExe, $resolvedIco)
Write-Host "Embedded icon into $resolvedExe"
