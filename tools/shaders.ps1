# Compiles assets\cena.hlsl with the compiler that comes with Windows.
# Run after changing it: powershell -File tools\shaders.ps1
$ErrorActionPreference='Stop'
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
[ComImport,Guid("8BA5FB08-5195-40e2-AC58-0D989C3A0102"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IBlob { [PreserveSig] IntPtr Data(); [PreserveSig] IntPtr Size(); }
public static class Shader {
  [DllImport("d3dcompiler_47.dll")] static extern int D3DCompile(byte[] src,IntPtr n,string name,IntPtr defs,IntPtr inc,string entry,string target,uint f1,uint f2,out IBlob code,out IBlob err);
  static byte[] Bytes(IBlob b){var r=new byte[(int)b.Size()];Marshal.Copy(b.Data(),r,0,r.Length);return r;}
  public static byte[] Compile(byte[] src,string entry,string target){IBlob c,e;
    int hr=D3DCompile(src,(IntPtr)src.Length,"cena.hlsl",IntPtr.Zero,IntPtr.Zero,entry,target,1u<<15,0,out c,out e);
    if(hr<0) throw new Exception(e==null?hr.ToString("x"):System.Text.Encoding.ASCII.GetString(Bytes(e)));
    return Bytes(c);}
}
'@
$assets=Join-Path (Split-Path $PSScriptRoot) 'assets'
$source=[IO.File]::ReadAllBytes("$assets\cena.hlsl")
foreach($s in @(('tela','vs_4_0'),('cena','ps_4_0'),('vidro','ps_4_0'))){
    $code=[Shader]::Compile($source,$s[0],$s[1])
    [IO.File]::WriteAllBytes("$assets\$($s[0]).cso",$code)
    "$($s[0]): $($code.Length) bytes"
}
