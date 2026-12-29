using System;
using Microsoft.Win32;
using System.IO;
using System.Diagnostics;
using System.Security.Cryptography;
class InstallerTest
{
    static void Verify(bool ok,string label){
        if(!ok) throw new Exception(label);
        Console.WriteLine("OK " + label);
    }
    static string Hash(string path){
        using(var s=File.OpenRead(path))
        using(var hash=SHA256.Create())return Convert.ToBase64String(hash.ComputeHash(s));
    }
    [STAThread] static void Main(string[] args){
        string dir=Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"Install-"+Guid.NewGuid().ToString("N"));
        string app=Path.Combine(dir,"Suite Print.exe"), un=Path.Combine(dir,"RemoveSuitePrint.exe"),
            language=Path.Combine(dir,"SuitePrint.language"), capture=Path.Combine(dir,"keep.png");
        string key=@"Software\SuitePrintTests\"+args[0];
        if(Registry.CurrentUser.OpenSubKey(key)!=null)throw new Exception("Already present");
        try {
            Setup.language=1;
            Setup.Install(dir,false);
            Verify(Hash(app)==Hash("Suite Print.exe")&&File.ReadAllText(language)=="pt-BR","fresh install and language");
            Verify(Hash(Path.Combine(dir,@"Media\ffmpeg.exe"))==Hash(@"Media\ffmpeg.exe"),"FFmpeg embedded checksum");
            Setup.RemoveMedia(dir);
            File.WriteAllText(capture,"preserve");
            File.Copy(@"tests\fixtures\SuitePrint-1.0.0.exe",app,true);
            string before=Hash(app);
            Setup.language=0;
            using(var locked=new FileStream(un,FileMode.Open,FileAccess.Read,FileShare.Read)){
                bool failed=false;
                try{Setup.Install(dir,false);}catch(IOException){failed=true;}catch(UnauthorizedAccessException){failed=true;}
                Verify(failed && Hash(app)==before && File.ReadAllText(language)=="pt-BR","rollback on locked file");
            }
            Setup.Install(dir,false);
            Verify(Hash(app)==Hash("Suite Print.exe")&&FileVersionInfo.GetVersionInfo(app).FileMajorPart==2,"upgrade from v1 to Rust");
            Verify(File.ReadAllText(capture)=="preserve"&&File.ReadAllText(language)=="en","keeps captures and updates language");
            Verify(Hash(Path.Combine(dir,@"Media\ffmpeg.exe"))==Hash(@"Media\ffmpeg.exe"),"upgrade installs NVENC backend");
            Setup.Install(dir,false);
            Verify(Hash(Path.Combine(dir,@"Media\ffmpeg.exe"))==Hash(@"Media\ffmpeg.exe"),"repeat update");
            using(var reg=Registry.CurrentUser.OpenSubKey(key)) Verify((string)reg.GetValue("DisplayVersion")=="2.5.0","version in test registry");
            Setup.Clean();
            Verify(!File.Exists(app)&&!File.Exists(un)&&!Directory.Exists(Path.Combine(dir,"Media"))&&File.Exists(capture)&&Registry.CurrentUser.OpenSubKey(key)==null,"removal keeps captures");
        } finally {
            Setup.RemoveMedia(dir);
            Registry.CurrentUser.DeleteSubKey(key,false);
            foreach(string file in new[]{app,un,language,capture})if(File.Exists(file))File.Delete(file);
            if(Directory.Exists(dir)&&Directory.GetFileSystemEntries(dir).Length==0)Directory.Delete(dir);
        }
    }
}
