# Read icon resources as data; never execute the PE. This preserves every
# resolution when packaging x64 or ARM64 on a 64-bit Windows host.
function Export-NotexIconGroup([string] $Executable, [string] $Output) {
    if (!('NotexBrandResources' -as [type])) {
        Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.IO;
using System.Runtime.InteropServices;
public static class NotexBrandResources {
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, ExactSpelling=true, SetLastError=true)]
    static extern IntPtr LoadLibraryExW(string path, IntPtr file, uint flags);
    [DllImport("kernel32.dll", ExactSpelling=true)] static extern bool FreeLibrary(IntPtr module);
    [DllImport("kernel32.dll", ExactSpelling=true, SetLastError=true)]
    static extern IntPtr FindResourceW(IntPtr module, IntPtr name, IntPtr type);
    [DllImport("kernel32.dll", ExactSpelling=true, SetLastError=true)] static extern uint SizeofResource(IntPtr module, IntPtr resource);
    [DllImport("kernel32.dll", ExactSpelling=true, SetLastError=true)] static extern IntPtr LoadResource(IntPtr module, IntPtr resource);
    [DllImport("kernel32.dll", ExactSpelling=true)] static extern IntPtr LockResource(IntPtr resource);
    static byte[] Read(IntPtr module, int name, int type) {
        IntPtr resource = FindResourceW(module, (IntPtr)name, (IntPtr)type);
        if (resource == IntPtr.Zero) throw new Win32Exception(Marshal.GetLastWin32Error());
        uint length = SizeofResource(module, resource);
        if (length == 0 || length > 16 * 1024 * 1024) throw new InvalidDataException("Invalid icon resource size.");
        IntPtr data = LockResource(LoadResource(module, resource));
        if (data == IntPtr.Zero) throw new Win32Exception(Marshal.GetLastWin32Error());
        byte[] bytes = new byte[length];
        Marshal.Copy(data, bytes, 0, bytes.Length);
        return bytes;
    }
    public static byte[] Icon(string path) {
        IntPtr module = LoadLibraryExW(path, IntPtr.Zero, 0x2 | 0x20);
        if (module == IntPtr.Zero) throw new Win32Exception(Marshal.GetLastWin32Error());
        try {
            byte[] group = Read(module, 101, 14);
            if (group.Length < 6 || BitConverter.ToUInt16(group, 0) != 0 || BitConverter.ToUInt16(group, 2) != 1)
                throw new InvalidDataException("Invalid application icon group.");
            int count = BitConverter.ToUInt16(group, 4);
            if (count < 1 || count > 256 || group.Length != 6 + 14 * count)
                throw new InvalidDataException("Invalid icon frame count.");
            byte[][] frames = new byte[count][];
            for (int index = 0; index < count; index++) {
                frames[index] = Read(module, BitConverter.ToUInt16(group, 6 + index * 14 + 12), 3);
                if (frames[index].Length != BitConverter.ToUInt32(group, 6 + index * 14 + 8))
                    throw new InvalidDataException("Icon frame size differs from group metadata.");
            }
            using (var stream = new MemoryStream())
            using (var writer = new BinaryWriter(stream)) {
                writer.Write(group, 0, 6);
                uint offset = (uint)(6 + 16 * count);
                for (int index = 0; index < count; index++) {
                    writer.Write(group, 6 + 14 * index, 8);
                    writer.Write((uint)frames[index].Length);
                    writer.Write(offset);
                    offset = checked(offset + (uint)frames[index].Length);
                }
                foreach (byte[] frame in frames) writer.Write(frame);
                return stream.ToArray();
            }
        } finally { FreeLibrary(module); }
    }
}
'@
    }
    $path = (Get-Item -LiteralPath $Executable).FullName
    [IO.File]::WriteAllBytes([IO.Path]::GetFullPath($Output), [NotexBrandResources]::Icon($path))
}
