using System;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Windows;
using Microsoft.Win32;

[assembly: AssemblyTitle("Suite Print Setup")]
[assembly: AssemblyCompany("Estevão Braga")]
[assembly: AssemblyVersion("3.0.0.0")]

// Installs, updates and removes. The window is in Window.cs.
static class Setup
{
    internal const string Version="3.0.0", Product="Suite Print", Exe=Product+".exe", Un="RemoveSuitePrint.exe", Lang="SuitePrint.language";
    const string Key=@"Software\Microsoft\Windows\CurrentVersion\Uninstall\EstevaoBraga.SuitePrint";
    static readonly string[] Codes={"en","pt-BR","ru","zh-CN","ja"};
    internal static int language;
    internal static string T(int row) { return Words[row,language]; }
    static string Root { get { return (string)Registry.GetValue(@"HKEY_CURRENT_USER\"+Key,"InstallLocation","") ?? ""; } }
    internal static bool Busy()
    {
        System.Threading.EventWaitHandle handle;
        if(!System.Threading.EventWaitHandle.TryOpenExisting(@"Local\ScreenShotGlass.Open.6FD09C43",out handle)) return false;
        handle.Dispose();
        return true;
    }
    [STAThread] static void Main(string[] args)
    {
        try
        {
            Page first=Page.Language;
            string mode=args.Length==1?args[0]:"";
            if(mode=="/remove" || mode=="/clean")
            {
                if(string.IsNullOrEmpty(Root)) return;
                if(mode=="/remove"?!string.Equals(Self,Path.Combine(Root,Un),StringComparison.OrdinalIgnoreCase):!IsCleaner) return;
                first=mode=="/remove"?Page.Ask:Page.Removing;
            }
            language=StartLanguage(mode=="");
            var app=new Application();
            // Ends without the crash window of Windows, but never in silence.
            app.DispatcherUnhandledException+=delegate(object s,System.Windows.Threading.DispatcherUnhandledExceptionEventArgs e) {
                e.Handled=true;
                Trouble.Tell(e.Exception.Message);
                app.Shutdown(1);
            };
            app.Run(new SetupWindow(first));
        }
        catch(Exception ex) { Trouble.Tell(ex.Message); }
    }
    static string Self { get { return Assembly.GetExecutingAssembly().Location; } }
    internal static bool Updating { get { return !string.IsNullOrEmpty(Root); } }
    internal static bool LinkTaken { get { return File.Exists(DesktopLink); } }
    internal static string StartFolder { get { return Updating?Root:Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"Programs",Product); } }
    /// The language of the installed app; for a new one, the language of Windows.
    static int StartLanguage(bool setup)
    {
        string file=Updating?Path.Combine(Root,Lang):null;
        if(file!=null && File.Exists(file)) return Math.Max(0,Array.IndexOf(Codes,File.ReadAllText(file).Trim()));
        if(!setup) return 0;
        string two=System.Globalization.CultureInfo.CurrentUICulture.TwoLetterISOLanguageName;
        return Math.Max(0,Array.FindIndex(Codes,c=>c.StartsWith(two)));
    }

    /// Part done, from 0 to 1, and the file at hand.
    internal static Action<double,string> Progress;
    static long copied, total;
    static void Begin()
    {
        copied=total=0;
        foreach(string name in new[]{"SuitePrintApp","RemoveApp","Encoder","EncoderLicense","EncoderNotice"})
            using(var s=Assembly.GetExecutingAssembly().GetManifestResourceStream(name)) total+=s.Length;
    }
    /// Counts what is read from the installer: the video encoder is compressed in it.
    static void Copy(Stream from,Stream to,Stream source,string dest)
    {
        var buffer=new byte[256*1024];
        long before=source.Position;
        int n;
        while((n=from.Read(buffer,0,buffer.Length))>0)
        {
            to.Write(buffer,0,n);
            var tell=Progress;
            if(tell!=null) tell(Math.Min(.99,(copied+source.Position-before)/(double)total),Path.GetFileName(dest));
        }
        copied+=source.Length;
    }

    static readonly string[] MediaFiles={@"Media\ffmpeg.exe",@"Media\LICENSE.txt",@"Media\FFmpeg.txt"};
    static void Extract(string name,string dest,bool compressed)
    {
        using(var input=Assembly.GetExecutingAssembly().GetManifestResourceStream(name))
        using(var output=new FileStream(dest,FileMode.CreateNew,FileAccess.Write))
        {
            if(compressed)
                using(var gzip=new System.IO.Compression.GZipStream(input,System.IO.Compression.CompressionMode.Decompress)) Copy(gzip,output,input,dest);
            else Copy(input,output,input,dest);
        }
    }
    static void ExtractMedia(string dir)
    {
        Directory.CreateDirectory(Path.Combine(dir,"Media"));
        Extract("Encoder",Path.Combine(dir,MediaFiles[0]),true);
        Extract("EncoderLicense",Path.Combine(dir,MediaFiles[1]),false);
        Extract("EncoderNotice",Path.Combine(dir,MediaFiles[2]),false);
    }
    internal static void RemoveMedia(string dir)
    {
        string path=Path.Combine(dir,"Media");
        if(!Directory.Exists(path)||(File.GetAttributes(path)&FileAttributes.ReparsePoint)!=0) return;
        foreach(string file in MediaFiles) File.Delete(Path.Combine(dir,file));
        if(Directory.GetFileSystemEntries(path).Length==0) Directory.Delete(path);
    }
    static string DesktopLink { get { return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory),Product+".lnk"); } }
    static void Shortcut(string target,bool create)
    {
        string path=DesktopLink;
        if(!create && !File.Exists(path)) return;
        if(create && File.Exists(path)) throw new IOException(T(22));
        dynamic shell=Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell"));
        dynamic link=shell.CreateShortcut(path);
        if(create)
        {
            link.TargetPath=target;
            link.WorkingDirectory=Path.GetDirectoryName(target);
            link.IconLocation=target+",0";
            link.Save();
        }
        else if(string.Equals((string)link.TargetPath,target,StringComparison.OrdinalIgnoreCase)) File.Delete(path);
    }
    /// The remover cannot delete itself: a copy in the temporary folder does it.
    internal static void StartCleaning()
    {
        string copy=Path.Combine(Path.GetTempPath(),"RemoveSuitePrint-"+Guid.NewGuid().ToString("N")+".exe");
        File.Copy(Path.Combine(Root,Un),copy);
        Process.Start(new ProcessStartInfo(copy,"/clean"){WorkingDirectory=Path.GetTempPath(),UseShellExecute=false});
    }
    static bool IsCleaner { get {
        return string.Equals(Path.GetDirectoryName(Self),Path.GetTempPath().TrimEnd('\\'),StringComparison.OrdinalIgnoreCase)
            && Path.GetFileName(Self).StartsWith("RemoveSuitePrint-");
    } }
    internal static void Clean()
    {
        string dir=Root;
        if(string.IsNullOrEmpty(dir)) return;
        string langPath=Path.Combine(dir,Lang), remover=Path.Combine(dir,Un);
        if(Busy()) throw new IOException(T(17));
        for(int i=0;i<40 && File.Exists(remover);i++)
        {
            try { File.Delete(remover); }
            catch(IOException) { System.Threading.Thread.Sleep(100); }
            catch(UnauthorizedAccessException) { System.Threading.Thread.Sleep(100); }
        }
        if(File.Exists(remover)) throw new IOException(T(17));
        string target=Path.Combine(dir,Exe);
        if((int)Registry.GetValue(@"HKEY_CURRENT_USER\"+Key,"Desktop",0)==1) Shortcut(target,false);
        File.Delete(target);
        File.Delete(langPath);
        RemoveMedia(dir);
        Registry.CurrentUser.DeleteSubKey(Key,false);
        if(Directory.Exists(dir) && Directory.GetFileSystemEntries(dir).Length==0) Directory.Delete(dir);
    }

    // Replace only files owned by this installation. Stage all data
    // first; a failed update restores the previous files in reverse order.
    internal static void Upgrade(string dir)
    {
        if(!Path.IsPathRooted(dir) || !String.Equals(dir,Root,StringComparison.OrdinalIgnoreCase) ||
            Path.GetPathRoot(dir)==dir || !Directory.Exists(dir) ||
            (File.GetAttributes(dir)&FileAttributes.ReparsePoint)!=0) throw new IOException(T(21));
        string[] names={Exe,Un,Lang};
        foreach(string file in names)
        {
            string old=Path.Combine(dir,file);
            if(!File.Exists(old) || (File.GetAttributes(old)&FileAttributes.ReparsePoint)!=0)
                throw new IOException(T(21));
        }
        string mediaRoot=Path.Combine(dir,"Media");
        bool hasMedia=Directory.Exists(mediaRoot);
        if(hasMedia)
        {
            if((File.GetAttributes(mediaRoot)&FileAttributes.ReparsePoint)!=0 ||
                !File.Exists(Path.Combine(dir,MediaFiles[2])) ||
                !File.ReadAllText(Path.Combine(dir,MediaFiles[2])).StartsWith("Suite Print ")) throw new IOException(T(21));
            foreach(string file in MediaFiles) if(!File.Exists(Path.Combine(dir,file)) ||
                (File.GetAttributes(Path.Combine(dir,file))&FileAttributes.ReparsePoint)!=0) throw new IOException(T(21));
            names=new[]{Exe,Un,Lang,MediaFiles[0],MediaFiles[1],MediaFiles[2]};
        }
        if(FileVersionInfo.GetVersionInfo(Path.Combine(dir,Exe)).ProductName!=Product)
            throw new IOException(T(21));
        string stage=Path.Combine(dir,".update-"+Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(stage);
        int count=0;
        bool committed=false,addedMedia=false;
        try
        {
            using(var app=Assembly.GetExecutingAssembly().GetManifestResourceStream("SuitePrintApp"))
            using(var dest=File.Create(Path.Combine(stage,Exe))) Copy(app,dest,app,Exe);
            Extract("RemoveApp",Path.Combine(stage,Un),false);
            ExtractMedia(stage);
            File.WriteAllText(Path.Combine(stage,Lang),Codes[language]);
            if(Busy()) throw new IOException(T(17));
            foreach(string file in names)
            {
                File.Replace(Path.Combine(stage,file),Path.Combine(dir,file),Path.Combine(stage,file+".old"));
                count++;
            }
            if(!hasMedia){ Directory.Move(Path.Combine(stage,"Media"),mediaRoot);addedMedia=true; }
            using(var key=Registry.CurrentUser.OpenSubKey(Key,true)) key.SetValue("DisplayVersion",Version);
            committed=true;
        }
        catch
        {
            if(addedMedia) RemoveMedia(dir);
            for(int i=count-1;i>=0;i--)
            {
                string file=names[i];
                File.Replace(Path.Combine(stage,file+".old"),Path.Combine(dir,file),null);
            }
            throw;
        }
        finally
        {
            try
            {
                foreach(string file in names) {
                    File.Delete(Path.Combine(stage,file));
                    if(committed)
                        File.Delete(Path.Combine(stage,file+".old"));
                }
                RemoveMedia(stage);
                Directory.Delete(stage);
            }
            catch(IOException) {}
            catch(UnauthorizedAccessException) {}
        }
    }

    internal static void Install(string dir,bool desktop)
    {
        if(Busy()) throw new IOException(T(17));
        Begin();
        if(!string.IsNullOrEmpty(Root)) { Upgrade(dir); return; }
        if(!System.Text.RegularExpressions.Regex.IsMatch(dir,@"^[A-Za-z]:\\") ||
            dir.Length>215 || Path.GetPathRoot(dir)==dir || File.Exists(dir) ||
            (Directory.Exists(dir) && Directory.GetFileSystemEntries(dir).Length!=0)) throw new IOException(T(16));
        if(desktop && File.Exists(DesktopLink)) throw new IOException(T(22));
        string target=Path.Combine(dir,Exe), langPath=Path.Combine(dir,Lang), remover=Path.Combine(dir,Un);
        bool existed=Directory.Exists(dir), linked=false, registered=false;
        var added=new System.Collections.Generic.List<string>();
        Directory.CreateDirectory(dir);
        try
        {
            using(var payload=Assembly.GetExecutingAssembly().GetManifestResourceStream("SuitePrintApp"))
            using(var output=new FileStream(target,FileMode.CreateNew,FileAccess.Write))
            {
                added.Add(target);
                Copy(payload,output,payload,target);
            }
            added.Add(remover);
            Extract("RemoveApp",remover,false);
            ExtractMedia(dir);
            using(var output=new FileStream(langPath,FileMode.CreateNew,FileAccess.Write))
            using(var writer=new StreamWriter(output)) { added.Add(langPath); writer.Write(Codes[language]); }
            if(desktop) { Shortcut(target,true); linked=true; }
            using(var key=Registry.CurrentUser.CreateSubKey(Key))
            {
                registered=true;
                key.SetValue("InstallLocation",dir);
                key.SetValue("DisplayName",Product);
                key.SetValue("Publisher","Estevão Braga");
                key.SetValue("DisplayVersion",Version);
                key.SetValue("DisplayIcon",target);
                key.SetValue("Desktop",desktop?1:0);
                key.SetValue("UninstallString","\""+remover+"\" /remove");
                key.SetValue("NoModify",1);
                key.SetValue("NoRepair",1);
            }
        }
        catch
        {
            if(registered) Registry.CurrentUser.DeleteSubKey(Key,false);
            if(linked) Shortcut(target,false);
            foreach(string file in added) File.Delete(file);
            RemoveMedia(dir);
            if(!existed && Directory.GetFileSystemEntries(dir).Length==0) Directory.Delete(dir);
            throw;
        }
    }

    internal static readonly string[] Terms={
"I am Estevão Braga, the developer of Suite Print. Do you agree to use this screen capture and editing app under the following terms?\n\nPrivacy\nScreenshots may include multiple displays. When you turn on recording or replay, Suite Print continuously captures display 1 and either desktop or selected app audio, including while minimized. Replay uses a temporary memory buffer. Recording writes locally. The microphone is off until you turn it on; then your voice is added to recordings and replay, and the app listens to it only during those or while its settings window is open. No telemetry or automatic sharing. Stop both modes to end video capture. FFmpeg is included under LGPLv3. See Media/FFmpeg.txt.\n\nYour files\nYou choose what to save and where. The app stores your language and shortcut locally. A folder synced by another service may upload files under that service’s settings. Only capture content you have permission to use and check for sensitive information before sharing.\n\nResponsibility\nTo the extent permitted by law, I accept no liability for damage to your device or loss of data resulting from use of this software. This does not limit mandatory rights or exclude liability that cannot legally be waived.\n\nAccept to install. If you disagree, cancel setup.",
"Sou Estevão Braga, desenvolvedor do Suite Print. Você aceita usar este programa de captura e edição de tela nas condições abaixo?\n\nPrivacidade\nO recorte pode incluir vários monitores. Ao ligar a gravação ou o replay, o Suite Print captura continuamente a tela 1 e o áudio do desktop ou do aplicativo escolhido, mesmo na bandeja. O replay usa memória temporária. Gravações e clipes salvos ficam em arquivos locais. O microfone vem desligado. Se você ligar, sua voz entra nas gravações e no replay, e o programa só o escuta durante eles ou com a janela de configurações aberta. Não coleta telemetria e não compartilha arquivos automaticamente. Desligue os dois modos para encerrar a captura de vídeo. Inclui FFmpeg sob LGPLv3. Consulte Media/FFmpeg.txt.\n\nSeus arquivos\nVocê escolhe o que salvar e onde. O idioma e o atalho ficam armazenados localmente. Se a pasta for sincronizada por outro serviço, ele poderá enviar arquivos conforme suas configurações. Capture apenas conteúdo autorizado e confira se há dados sensíveis antes de compartilhar.\n\nResponsabilidade\nNa medida permitida pela legislação aplicável, não me responsabilizo por danos ao seu dispositivo ou perda de dados decorrentes do uso do programa. Permanecem garantidos os direitos obrigatórios e as responsabilidades que a lei não permite excluir.\n\nAceite para instalar. Se discordar, cancele a instalação.",
"Меня зовут Эстеван Брага (Estevão Braga). Я разработал Suite Print. Вы согласны использовать программу для создания и редактирования снимков экрана на следующих условиях?\n\nКонфиденциальность\nСнимки могут охватывать несколько мониторов. Запись и повтор непрерывно захватывают экран 1 и звук системы либо выбранного приложения, в том числе в трее. Повтор хранится в памяти, видео сохраняется локально. Микрофон выключен, пока вы его не включите. Тогда голос добавляется в запись и повтор, а программа слушает его только во время них или при открытом окне настроек. Без телеметрии и отправки файлов. Отключите оба режима для остановки. FFmpeg LGPLv3, см. Media/FFmpeg.txt.\n\nВаши файлы\nВы выбираете, что и куда сохранить. Язык и сочетание клавиш хранятся локально. Служба синхронизации папки может загружать файлы согласно своим настройкам. Снимайте только разрешённые материалы и проверяйте снимки на наличие личных данных перед отправкой.\n\nОтветственность\nВ пределах, разрешённых законом, я не отвечаю за повреждение устройства или потерю данных в результате использования программы. Обязательные права и установленная законом неотменяемая ответственность сохраняются.\n\nПримите условия для установки. Если вы не согласны, отмените установку.",
"我是 Suite Print 的开发者 Estevão Braga。您是否同意按照以下条款使用这款截图和编辑软件？\n\n隐私\n截图可能包含多个显示器。开启录制或回放后，即使在托盘中，也会持续捕获屏幕 1 和桌面或选定程序的声音。回放缓存在内存中，视频保存在本地。麦克风默认关闭。开启后，您的声音会加入录制和回放，且仅在录制、回放或设置窗口打开时使用麦克风。无遥测或自动上传。关闭两项功能以停止捕获。FFmpeg LGPLv3，见 Media/FFmpeg.txt。\n\n您的文件\n您自行决定保存的内容和位置。语言和快捷键设置保存在本地。如果其他服务同步该文件夹，该服务可能会根据其设置上传文件。请仅截取获准使用的内容，并在分享前检查敏感信息。\n\n责任\n在适用法律允许的范围内，我不对使用本软件造成的设备损坏或数据丢失承担责任。本条款不限制法定权利，也不排除依法不得免除的责任。\n\n接受条款即可安装。如不同意，请取消安装。",
"Suite Print の開発者 Estevão Braga です。画面の撮影と編集を行うこのアプリを、以下の条件に同意して利用しますか？\n\nプライバシー\n画面撮影には複数のモニターが含まれます。録画またはリプレイを有効にすると、常駐中も画面 1 とデスクトップまたは選択したアプリの音声を取得します。リプレイは一時メモリ、動画はローカルに保存します。マイクは初期状態でオフです。オンにすると声が録画とリプレイに入り、その動作中か設定画面の表示中だけマイクを使用します。テレメトリ、自動送信は使用しません。停止するには両方をオフにします。FFmpeg LGPLv3。Media/FFmpeg.txt を参照してください。\n\nファイル\n保存内容と保存先は利用者が選びます。言語とショートカットは端末に保存されます。他のサービスがフォルダーを同期する場合、その設定に従ってファイルがアップロードされることがあります。許可された内容のみを撮影し、共有前に機密情報がないか確認してください。\n\n責任\n適用法令で認められる範囲で、本ソフトウェアの使用による端末の損傷やデータの消失について、私は責任を負いません。法令上の権利や免除できない責任には影響しません。\n\n同意するとインストールできます。同意しない場合はキャンセルしてください。"
    };
    static readonly string[,] Words={
        { "Setup", "Instalação", "Установка", "安装", "セットアップ" },
        { "Choose your language", "Escolha seu idioma", "Выберите язык", "选择语言", "言語を選択" },
        { "This language will be used for setup and the app.", "O instalador e o aplicativo usarão este idioma.", "Этот язык будет использоваться в установщике и приложении.", "安装程序和应用将使用此语言。", "セットアップとアプリでこの言語を使います。" },
        { "Next", "Avançar", "Далее", "下一步", "次へ" },
        { "Back", "Voltar", "Назад", "上一步", "戻る" },
        { "Cancel", "Cancelar", "Отмена", "取消", "キャンセル" },
        { "Terms of use and privacy", "Termos de uso e privacidade", "Условия использования и конфиденциальность", "使用条款和隐私", "利用規約とプライバシー" },
        { "I have read and accept these terms.", "Li e aceito estes termos.", "Я прочитал(а) и принимаю эти условия.", "我已阅读并接受以上条款。", "利用規約を読み、同意します。" },
        { "Installation options", "Opções de instalação", "Параметры установки", "安装选项", "インストール設定" },
        { "Install for your Windows account in this folder", "Instalar para sua conta do Windows nesta pasta", "Папка установки для вашей учётной записи Windows", "为当前 Windows 用户安装到此文件夹", "現在の Windows ユーザー用のインストール先" },
        { "Browse…", "Procurar…", "Обзор…", "浏览…", "参照…" },
        { "Create a desktop shortcut", "Criar atalho na área de trabalho", "Создать ярлык на рабочем столе", "创建桌面快捷方式", "デスクトップにショートカットを作成" },
        { "Install", "Instalar", "Установить", "安装", "インストール" },
        { "Installation complete", "Instalação concluída", "Установка завершена", "安装完成", "インストール完了" },
        { "Launch Suite Print", "Abrir o Suite Print", "Запустить Suite Print", "启动 Suite Print", "Suite Print を起動" },
        { "Finish", "Concluir", "Готово", "完成", "完了" },
        { "Choose an empty folder with a full local path.", "Escolha uma pasta vazia com caminho local completo.", "Укажите полный локальный путь к пустой папке.", "请输入空文件夹的完整本地路径。", "空のフォルダーをローカルの絶対パスで指定してください。" },
        { "Exit Suite Print from the system tray first.", "Primeiro, saia do Suite Print pelo ícone na bandeja.", "Сначала закройте Suite Print через значок в трее.", "请先从系统托盘退出 Suite Print。", "先にシステムトレイから Suite Print を終了してください。" },
        { "Uninstall", "Desinstalar", "Удалить", "卸载", "アンインストール" },
        { "Remove Suite Print? Saved screenshots will be kept.", "Remover o Suite Print? As capturas salvas serão mantidas.", "Удалить Suite Print? Снимки сохранятся.", "卸载 Suite Print？已保存的截图将会保留。", "Suite Print を削除しますか？保存済みの画像は残ります。" },
        { "Suite Print has been removed.", "Suite Print foi removido.", "Suite Print удалён.", "已卸载 Suite Print。", "Suite Print を削除しました。" },
        { "Uninstall your existing copy in Windows Settings first.", "Desinstale a versão instalada nas Configurações do Windows primeiro.", "Сначала удалите установленную версию в параметрах Windows.", "请先在 Windows 设置中卸载现有版本。", "先に Windows の設定から既存のアプリを削除してください。" },
        { "A desktop shortcut already exists. Rename it or clear the shortcut option.", "Já existe um atalho na área de trabalho. Renomeie-o ou desmarque a opção.", "Ярлык уже существует. Переименуйте его или снимите флажок.", "桌面快捷方式已存在。请重命名或取消勾选。", "ショートカットが既にあります。名前を変えるかチェックを外してください。" },
        { "Default folder for screenshots", "Pasta padrão para capturas", "Папка для снимков по умолчанию", "默认截图文件夹", "画像の既定の保存先" },
        { "Installed in", "Instalado em", "Папка программы", "安装位置", "インストール先" },
        { "Close", "Fechar", "Закрыть", "关闭", "閉じる" },
        { "The operation could not be completed.", "Não foi possível concluir a operação.", "Не удалось завершить операцию.", "操作未完成。", "操作を完了できませんでした。" },
        { "Use Browse to choose a parent folder. Setup adds a Suite Print subfolder.", "Escolha a pasta em Procurar. O instalador acrescenta a subpasta Suite Print.", "Выберите папку через «Обзор». Будет добавлена подпапка Suite Print.", "使用“浏览”选择父文件夹，安装程序将添加 Suite Print 子文件夹。", "「参照」で選んだ場所に Suite Print フォルダーを追加します。" },
        { "Update Suite Print", "Atualizar o Suite Print", "Обновить Suite Print", "更新 Suite Print", "Suite Print を更新" },
        { "Version 3.0.0 keeps your screenshots, shortcut and settings.", "A versão 3.0.0 mantém suas capturas, o atalho e as preferências.", "Снимки и настройки сохранятся.", "保留截图、快捷键和设置。", "画像と設定は保持されます。" },
        { "Update", "Atualizar", "Обновить", "更新", "更新する" },
        { "Installing…", "Instalando…", "Установка…", "正在安装…", "インストール中…" },
        { "Updating…", "Atualizando…", "Обновление…", "正在更新…", "更新中…" },
        { "Uninstalling…", "Desinstalando…", "Удаление…", "正在卸载…", "アンインストール中…" },
        { "All done", "Tudo pronto", "Готово", "已完成", "完了しました" },
        { "Update complete", "Atualização concluída", "Обновление завершено", "更新完成", "更新が完了しました" },
        { "Where to install", "Onde instalar", "Куда установить", "安装到哪里", "インストールする場所" },
        { "Choose this folder", "Usar esta pasta", "Выбрать эту папку", "使用此文件夹", "このフォルダーを使う" },
        { "No folders in here", "Nenhuma pasta aqui dentro", "Здесь нет папок", "此处没有文件夹", "フォルダーはありません" },
        { "This folder cannot be opened.", "Não foi possível abrir esta pasta.", "Не удалось открыть эту папку.", "无法打开此文件夹。", "このフォルダーを開けません。" },
        { "This computer", "Este computador", "Этот компьютер", "此电脑", "この PC" },
        { "Up one level", "Subir um nível", "На уровень выше", "上一级", "一つ上へ" },
    };
}




