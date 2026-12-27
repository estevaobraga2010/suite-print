using System;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Shell;
using System.Windows.Threading;

enum Page { Language, Terms, Options, Work, Done, Ask, Removing, Removed, Failed }

class SetupWindow : Window
{
    const double Side=300;
    readonly Mark mark=new Mark();
    readonly Grid stage=new Grid();
    readonly Push next=new Push(Look.Accent,Look.AccentHover), back=new Push(Look.Control,Look.Hover);
    readonly StackPanel dots=new StackPanel { Orientation=Orientation.Horizontal, HorizontalAlignment=HorizontalAlignment.Center };
    readonly Corner close, minimize;
    readonly DispatcherTimer watch=new DispatcherTimer { Interval=TimeSpan.FromMilliseconds(400) };
    readonly bool updating=Setup.Updating;
    // What the user chose lives here; pages are rebuilt when shown.
    internal bool Accepted, Desktop=!Setup.LinkTaken, Launch=true;
    internal string Folder=Setup.StartFolder, Error;
    Page page;
    Panel shown;
    Action relabel;
    TextBlock notice, percent, detail;
    System.Windows.Shapes.Rectangle bar;
    Toggle accept;
    bool ready;
    internal bool Working { get { return page==Page.Work || page==Page.Removing; } }
    // The name never breaks in two lines.
    static string T(int i) { return Setup.T(i).Replace(Setup.Product,"Suite\u00a0Print"); }

    internal SetupWindow(Page first)
    {
        Title=Setup.Product+"  ·  "+T(first>=Page.Ask?18:0);
        Width=880; Height=560;
        WindowStartupLocation=WindowStartupLocation.CenterScreen;
        ResizeMode=ResizeMode.CanMinimize;
        Background=Brushes.Black;
        UseLayoutRounding=true;
        TextOptions.SetTextRenderingMode(this,TextRenderingMode.Grayscale);
        FontFamily=Look.Font(Setup.language);
        WindowChrome.SetWindowChrome(this,new WindowChrome { CaptionHeight=44, ResizeBorderThickness=new Thickness(0), GlassFrameThickness=new Thickness(0,0,0,1), CornerRadius=new CornerRadius(0) });

        var root=new Grid();
        root.ColumnDefinitions.Add(new ColumnDefinition { Width=new GridLength(Side) });
        root.ColumnDefinitions.Add(new ColumnDefinition());
        Content=new Border { BorderBrush=Look.B(Look.Line), BorderThickness=new Thickness(1), Child=root };

        var side=new Grid();
        var brand=new StackPanel { VerticalAlignment=VerticalAlignment.Center, Margin=new Thickness(0,0,0,18) };
        brand.Children.Add(mark);
        var name=Look.Text(30,Look.White,true);
        name.Text=Setup.Product;
        name.HorizontalAlignment=HorizontalAlignment.Center;
        name.Margin=new Thickness(0,4,0,6);
        brand.Children.Add(name);
        var version=Look.Text(14,Look.Muted,false);
        version.Text=Setup.Version;
        version.HorizontalAlignment=HorizontalAlignment.Center;
        brand.Children.Add(version);
        side.Children.Add(brand);
        dots.VerticalAlignment=VerticalAlignment.Bottom;
        dots.Margin=new Thickness(0,0,0,38);
        for(int i=0;i<4;i++) dots.Children.Add(new Border { Width=8, Height=8, CornerRadius=new CornerRadius(4), Margin=new Thickness(4,0,4,0), Background=Look.B(Look.Hover) });
        side.Children.Add(dots);
        root.Children.Add(side);

        var main=new DockPanel { Margin=new Thickness(0,0,20,20) };
        Grid.SetColumn(main,1);
        root.Children.Add(main);
        close=new Corner("M1,1 L11,11 M11,1 L1,11",T(25),true);
        minimize=new Corner("M1,6 L11,6","—",false);
        close.Click+=delegate { Close(); };
        minimize.Click+=delegate { WindowState=WindowState.Minimized; };
        var corners=new StackPanel { Orientation=Orientation.Horizontal, HorizontalAlignment=HorizontalAlignment.Right, VerticalAlignment=VerticalAlignment.Top };
        corners.Children.Add(minimize);
        corners.Children.Add(close);
        Grid.SetColumn(corners,1);
        root.Children.Add(corners);

        var foot=new DockPanel { Margin=new Thickness(0,16,0,0), LastChildFill=false };
        DockPanel.SetDock(foot,Dock.Bottom);
        DockPanel.SetDock(next,Dock.Right);
        DockPanel.SetDock(back,Dock.Left);
        next.MinWidth=160; back.MinWidth=120;
        next.IsDefault=true;
        foot.Children.Add(next);
        foot.Children.Add(back);
        main.Children.Add(foot);
        main.Children.Add(new Border { Margin=new Thickness(0,48,0,0), CornerRadius=new CornerRadius(18), Background=Look.B(Look.Panel), Child=stage, ClipToBounds=true });

        next.Click+=delegate { Forward(); };
        back.Click+=delegate { if(page==Page.Ask) Close(); else Go(page-1); };
        watch.Tick+=delegate { Notice(); };
        PreviewKeyDown+=delegate(object s,KeyEventArgs e) { if(e.Key==Key.Escape) { e.Handled=true; Close(); } };
        MouseMove+=delegate(object s,MouseEventArgs e) { mark.LookAt(e.GetPosition(mark)); };
        MouseLeave+=delegate { mark.LookAhead(); };
        // Never leave half an installation behind.
        Closing+=delegate(object s,System.ComponentModel.CancelEventArgs e) { if(Working) { e.Cancel=true; mark.Refuse(); } };
        Closed+=delegate { watch.Stop(); };
        page=first;
        if(first>=Page.Ask) { dots.Visibility=Visibility.Hidden; mark.Tone(Look.Red); }
        Show(first,1);
        mark.Enter();
        ready=true;
        Loaded+=delegate { if(next.IsVisible) next.Focus(); };
        if(first==Page.Removing) ContentRendered+=delegate { Run(Setup.Clean,Page.Removed); };
    }

    // ---- Pages

    TextBlock Say(Panel into,int row,double size,Color color,bool bold,double under)
    {
        var text=Look.Text(size,color,bold);
        text.Margin=new Thickness(0,0,0,under);
        text.HorizontalAlignment=HorizontalAlignment.Left;
        text.Text=T(row);
        relabel+=delegate { Move.Words(text,T(row)); };
        into.Children.Add(text);
        return text;
    }
    static T Dock_<T>(T item,Dock side) where T:UIElement { DockPanel.SetDock(item,side); return item; }
    Panel Build(Page p)
    {
        relabel=null; notice=null; percent=null; accept=null;
        var box=new DockPanel { Margin=new Thickness(28,24,28,24), LastChildFill=false };
        int title=p==Page.Language?1:p==Page.Terms?6:p==Page.Options?(updating?28:8):p==Page.Work?(updating?32:31):p==Page.Done?(updating?35:13)
            :p==Page.Ask?18:p==Page.Removing?33:p==Page.Removed?34:26;
        Dock_(Say(box,title,25,Look.White,true,8),Dock.Top);
        if(p==Page.Language)
        {
            Dock_(Say(box,2,15,Look.Soft,false,18),Dock.Top);
            var list=Dock_(new Choices(new[]{"English","Português (Brasil)","Русский","简体中文","日本語"},Setup.language),Dock.Top);
            list.Chosen+=delegate(int i) {
                if(i==Setup.language) return;
                Setup.language=i;
                Accepted=false;
                FontFamily=Look.Font(i);
                Title=Setup.Product+"  ·  "+T(0);
                AutomationProperties.SetName(close,T(25));
                if(relabel!=null) relabel();
                Buttons();
            };
            box.Children.Add(list);
        }
        if(p==Page.Terms)
        {
            accept=Dock_(new Toggle(true) { Margin=new Thickness(0,14,0,0) },Dock.Bottom);
            accept.Say(T(7));
            accept.IsChecked=Accepted;
            RoutedEventHandler change=delegate { Accepted=accept.IsChecked==true; Buttons(); if(Accepted) mark.Snap(); };
            accept.Checked+=change;
            accept.Unchecked+=change;
            var text=new StackPanel { Margin=new Thickness(18,16,18,16) };
            foreach(string part in Setup.Terms[Setup.language].Split(new[]{"\n\n"},StringSplitOptions.None))
            {
                int cut=part.IndexOf('\n');
                if(cut>0)
                {
                    var head=Look.Text(15,Look.White,true);
                    head.Text=part.Substring(0,cut);
                    head.Margin=new Thickness(0,0,0,5);
                    text.Children.Add(head);
                }
                var body=Look.Text(14,Look.Soft,false);
                body.Text=part.Substring(cut+1);
                body.LineHeight=21;
                body.Margin=new Thickness(0,0,0,16);
                text.Children.Add(body);
            }
            var scroll=(ScrollViewer)Look.Xaml(Scroll);
            scroll.FocusVisualStyle=Look.Focus;
            scroll.Content=text;
            box.Children.Add(accept);
            box.Children.Add(new Border { CornerRadius=new CornerRadius(12), Background=Brushes.Black, Child=scroll, Margin=new Thickness(0,8,0,0) });
            box.LastChildFill=true;
        }
        if(p==Page.Options)
        {
            Dock_(Say(box,updating?29:9,15,Look.Soft,false,14),Dock.Top);
            var row=Dock_(new DockPanel { Margin=new Thickness(0,0,0,12) },Dock.Top);
            if(!updating)
            {
                var browse=Dock_(new Push(Look.Control,Look.Hover) { Margin=new Thickness(10,0,0,0) },Dock.Right);
                browse.Say(T(10));
                row.Children.Add(browse);
                browse.Click+=delegate {
                    string pick=FolderPicker.Ask(this,T(8));
                    if(pick==null) return;
                    Folder=string.Equals(Path.GetFileName(pick),Setup.Product,StringComparison.OrdinalIgnoreCase)?pick:Path.Combine(pick,Setup.Product);
                    ((TextBox)row.Tag).Text=Folder;
                    ((TextBox)row.Tag).ScrollToHorizontalOffset(double.MaxValue);
                };
            }
            var field=(TextBox)Look.Xaml(Field);
            field.Text=Folder;
            field.IsReadOnly=updating;
            field.FocusVisualStyle=null;
            field.CaretBrush=Brushes.White;
            AutomationProperties.SetName(field,T(9));
            var edge=Look.B(Look.Black);
            field.BorderBrush=edge;
            field.GotKeyboardFocus+=delegate { Move.Tint(edge,Look.Accent); };
            field.LostKeyboardFocus+=delegate { Move.Tint(edge,Look.Black); };
            field.TextChanged+=delegate { Folder=field.Text; if(Error!=null) { Error=null; Notice(); } };
            // Of a long path, the end says more.
            field.Loaded+=delegate { field.ScrollToHorizontalOffset(double.MaxValue); };
            row.Tag=field;
            row.Children.Add(field);
            box.Children.Add(row);
            if(!updating)
            {
                Dock_(Say(box,27,14,Look.Muted,false,18),Dock.Top);
                var link=Dock_(new Toggle(false),Dock.Top);
                link.Say(T(11));
                link.IsChecked=Desktop;
                RoutedEventHandler change=delegate { Desktop=link.IsChecked==true; if(Error!=null) { Error=null; Notice(); } };
                link.Checked+=change;
                link.Unchecked+=change;
                box.Children.Add(link);
            }
        }
        if(p==Page.Work || p==Page.Removing)
        {
            var foot=Dock_(new StackPanel(),Dock.Bottom);
            percent=Look.Text(76,Look.White,true);
            percent.Text=p==Page.Work?"0%":"";
            Typography(percent);
            foot.Children.Add(percent);
            var track=new Grid { Height=10, Margin=new Thickness(0,8,0,14), Visibility=p==Page.Work?Visibility.Visible:Visibility.Hidden };
            track.Children.Add(new Border { CornerRadius=new CornerRadius(5), Background=Look.B(Look.Control) });
            bar=new System.Windows.Shapes.Rectangle { Fill=Look.B(Look.Accent), RadiusX=5, RadiusY=5, HorizontalAlignment=HorizontalAlignment.Left, Width=0 };
            track.Children.Add(bar);
            foot.Children.Add(track);
            detail=Look.Text(14,Look.Muted,false);
            detail.TextWrapping=TextWrapping.NoWrap;
            detail.TextTrimming=TextTrimming.CharacterEllipsis;
            detail.Text=" ";
            foot.Children.Add(detail);
            box.Children.Add(foot);
        }
        if(p==Page.Done)
        {
            Place(box,T(24),Folder);
            Place(box,T(23),Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.MyPictures),Setup.Product));
            var open=Dock_(new Toggle(false),Dock.Bottom);
            open.Say(T(14));
            open.IsChecked=Launch;
            open.Checked+=delegate { Launch=true; };
            open.Unchecked+=delegate { Launch=false; };
            box.Children.Add(open);
        }
        if(p==Page.Ask) Dock_(Say(box,19,16,Look.Soft,false,0),Dock.Top);
        if(p==Page.Removed) Dock_(Say(box,20,16,Look.Soft,false,0),Dock.Top);
        if(p==Page.Options || p==Page.Ask || p==Page.Failed || p==Page.Done)
        {
            notice=Look.Text(14,Look.Amber,false);
            notice.Margin=new Thickness(0,16,0,0);
            notice.VerticalAlignment=VerticalAlignment.Top;
            box.Children.Add(Dock_(notice,Dock.Top));
        }
        return box;
    }
    static void Typography(TextBlock t) { System.Windows.Documents.Typography.SetNumeralAlignment(t,FontNumeralAlignment.Tabular); }
    void Place(Panel box,string label,string path)
    {
        var card=new StackPanel { Margin=new Thickness(16,11,16,12) };
        var small=Look.Text(13,Look.Muted,false);
        small.Text=label;
        small.Margin=new Thickness(0,0,0,3);
        var text=Look.Text(14,Look.White,false);
        text.TextWrapping=TextWrapping.NoWrap;
        text.TextTrimming=TextTrimming.CharacterEllipsis;
        text.Text=path;
        text.ToolTip=path;
        card.Children.Add(small);
        card.Children.Add(text);
        box.Children.Add(Dock_(new Border { Background=Look.B(Look.Tile), CornerRadius=new CornerRadius(12), Child=card, Margin=new Thickness(0,8,0,2) },Dock.Top));
    }

    // ---- Moving between pages

    internal void Go(Page to)
    {
        int way=to>page?1:-1;
        page=to;
        Show(to,way);
        if(to<=Page.Options) mark.Snap();
        next.Focus();
    }
    void Show(Page p,int way)
    {
        if(shown!=null)
        {
            // Leaves the way it was going, faster than the next one arrives.
            var old=shown;
            old.IsHitTestVisible=false;
            old.IsEnabled=false;
            var off=new TranslateTransform();
            old.RenderTransform=off;
            Move.To(off,TranslateTransform.XProperty,-18*way,130,Curve.Out);
            Move.To(old,OpacityProperty,0,130,Curve.Out,0,delegate { stage.Children.Remove(old); });
        }
        shown=Build(p);
        stage.Children.Add(shown);
        int i=0;
        foreach(UIElement child in shown.Children)
        {
            var at=new TranslateTransform();
            var toggle=child as Toggle;
            // Toggles keep their own transform for the shake.
            if(toggle!=null) at=toggle.Slip; else child.RenderTransform=at;
            int wait=(ready?50:260)+i++*40;
            Move.From(at,TranslateTransform.XProperty,26*way,0,280,Curve.Out,wait);
            Move.From(child,OpacityProperty,0,1,220,Curve.Out,wait);
        }
        Buttons();
        Notice();
        bool busy=p==Page.Options || p==Page.Ask || p==Page.Done;
        if(busy) watch.Start(); else watch.Stop();
        int step=Math.Min((int)p,3);
        for(int d=0;d<4;d++)
        {
            var dot=(Border)dots.Children[d];
            Move.To(dot,WidthProperty,d==step?28:8,260,Curve.Out);
            Move.Tint((SolidColorBrush)dot.Background,p==Page.Done?Look.Green:d<=step?Look.Accent:Look.Hover,260);
        }
    }
    void Buttons()
    {
        next.Say(T(page==Page.Options?(updating?30:12):page==Page.Done?15:page==Page.Ask?18:page>=Page.Removed?25:3));
        back.Say(T(page==Page.Ask?5:4));
        Fade(next,!Working);
        Fade(back,page==Page.Terms || page==Page.Options || page==Page.Ask);
        Fade(close,!Working);
        bool dim=page==Page.Terms && !Accepted;
        if(page==Page.Ask) next.Paint(Look.Red,Look.RedHover,Look.Black);
        else if(page==Page.Done) next.Paint(Look.Green,Look.C(0x5cf0a6),Look.Black);
        else if(dim || page>=Page.Removed) next.Paint(Look.Control,Look.Hover,dim?Look.Muted:Look.White);
        else next.Paint(Look.Accent,Look.AccentHover,Look.White);
    }
    static void Fade(Control c,bool on)
    {
        if(on) c.Visibility=Visibility.Visible;
        c.IsHitTestVisible=on;
        c.IsEnabled=on;
        Move.To(c,OpacityProperty,on?1:0,on?200:120,Curve.Out,0,delegate { if(!c.IsEnabled) c.Visibility=Visibility.Hidden; });
    }
    /// The app must be closed first. Notices by itself when it is.
    void Notice()
    {
        if(notice==null) return;
        bool blocked=(page==Page.Options || page==Page.Ask) && Setup.Busy();
        string text=Error ?? (blocked?T(17):"");
        if(page<=Page.Options || page==Page.Ask) mark.Tone(text!=""?Look.Amber:page==Page.Ask?Look.Red:Look.Accent);
        if((string)(notice.Tag ?? "")==text) return;
        notice.Tag=null;
        if(text=="") { var gone=notice; Move.To(gone,OpacityProperty,0,140,Curve.Out,0,delegate { gone.Text=""; }); }
        else { notice.Text=text; Move.From(notice,OpacityProperty,0,1,200,Curve.Out); }
        notice.Tag=text;
    }
    void Refuse(TranslateTransform what) { Move.Shake(what); mark.Refuse(); }

    // ---- Doing it

    internal void Forward()
    {
        if(Working) return;
        if(page==Page.Terms && !Accepted) { Refuse(accept.Slip); return; }
        if(page==Page.Options || page==Page.Ask)
        {
            if(Setup.Busy()) { Error=null; Notice(); Refuse(next.Slip); return; }
        }
        if(page==Page.Options)
        {
            string path=Folder.Trim().TrimEnd('\\');
            try
            {
                if(!System.Text.RegularExpressions.Regex.IsMatch(path,@"^[A-Za-z]:\\")) throw new IOException(T(16));
                path=Path.GetFullPath(path);
            }
            catch(Exception) { Fail(T(16)); return; }
            Folder=path;
            bool desktop=Desktop;
            Error=null;
            Go(Page.Work);
            Run(delegate { Setup.Install(path,desktop); },Page.Done);
            return;
        }
        if(page==Page.Ask)
        {
            try { Setup.StartCleaning(); Close(); }
            catch(Exception ex) { Fail(ex.Message); }
            return;
        }
        if(page==Page.Done)
        {
            if(Launch && !Setup.Busy())
                try { Process.Start(new ProcessStartInfo(Path.Combine(Folder,Setup.Exe)) { WorkingDirectory=Folder }); }
                catch(Exception ex) { Fail(ex.Message); return; }
            Close();
            return;
        }
        if(page>=Page.Removed) { Close(); return; }
        Go(page+1);
    }
    void Fail(string why) { Error=why; Notice(); Refuse(next.Slip); }
    void Report(double p,string file)
    {
        // Real bytes, never ahead of them; the easing only joins one report to the next.
        mark.Progress(p,180);
        if(bar.Parent==null) return;
        Move.To(bar,WidthProperty,p*((FrameworkElement)bar.Parent).ActualWidth,180,Curve.Out);
        percent.Text=(int)(p*100)+"%";
        if(file!=null) detail.Text=file;
    }
    void Run(Action work,Page after)
    {
        bool removing=page==Page.Removing;
        if(!removing) mark.Work(Look.Accent);
        double sent=0;
        Setup.Progress=delegate(double p,string file) {
            if(p-sent<.01 && p<1) return;
            sent=p;
            Dispatcher.BeginInvoke(new Action(delegate { if(!removing) Report(p,file); }));
        };
        var thread=new Thread(delegate() {
            string why=null;
            try { work(); }
            catch(Exception ex) { why=ex.Message; }
            Setup.Progress=null;
            Dispatcher.BeginInvoke(new Action(delegate { Finish(why,after); }));
        });
        // The shortcut is made by a COM object of the shell.
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
    }
    void Finish(string why,Page after)
    {
        if(why!=null)
        {
            Error=why;
            if(page==Page.Work) { mark.Rest(Look.Amber); Go(Page.Options); }
            else { mark.Tone(Look.Amber); Go(Page.Failed); }
            mark.Refuse();
            return;
        }
        if(after==Page.Removed) { mark.Tone(Look.Faint); Go(after); return; }
        Report(1,null);
        // Lets the bar reach the end before the page changes.
        var wait=new DispatcherTimer { Interval=TimeSpan.FromMilliseconds(Move.Instant?1:260) };
        wait.Tick+=delegate { wait.Stop(); mark.Finish(Look.Green); Go(after); };
        wait.Start();
    }

    const string Field="<TextBox FontSize='14' FontWeight='SemiBold' Foreground='White' SelectionBrush='#2B65FF' Height='44' VerticalContentAlignment='Center'>"
        +"<TextBox.Template><ControlTemplate TargetType='TextBox'><Border Background='Black' BorderBrush='{TemplateBinding BorderBrush}' BorderThickness='2' CornerRadius='10' Padding='10,0'>"
        +"<ScrollViewer x:Name='PART_ContentHost' VerticalAlignment='Center' Focusable='False'/></Border></ControlTemplate></TextBox.Template></TextBox>";
    const string Scroll="<ScrollViewer VerticalScrollBarVisibility='Auto' Focusable='True'><ScrollViewer.Resources><Style TargetType='ScrollBar'><Setter Property='Width' Value='14'/><Setter Property='MinWidth' Value='14'/>"
        +"<Setter Property='Template'><Setter.Value><ControlTemplate TargetType='ScrollBar'><Border Background='Transparent' Padding='4,10'><Track x:Name='PART_Track' IsDirectionReversed='True'>"
        +"<Track.DecreaseRepeatButton><RepeatButton Command='ScrollBar.PageUpCommand' Opacity='0' Focusable='False'/></Track.DecreaseRepeatButton>"
        +"<Track.IncreaseRepeatButton><RepeatButton Command='ScrollBar.PageDownCommand' Opacity='0' Focusable='False'/></Track.IncreaseRepeatButton>"
        +"<Track.Thumb><Thumb><Thumb.Template><ControlTemplate TargetType='Thumb'><Border x:Name='grip' CornerRadius='3' Background='#5E5E68'/>"
        +"<ControlTemplate.Triggers><Trigger Property='IsMouseOver' Value='True'><Setter TargetName='grip' Property='Background' Value='#9C9CA6'/></Trigger></ControlTemplate.Triggers></ControlTemplate></Thumb.Template></Thumb></Track.Thumb>"
        +"</Track></Border></ControlTemplate></Setter.Value></Setter></Style></ScrollViewer.Resources></ScrollViewer>";
}

// The folder chooser of current Windows; the one in WinForms is from the nineties.
static class FolderPicker
{
    [ComImport,Guid("DC1C5A9C-E88A-4dde-A5A1-60F82A20AEF7")] class Dialog {}
    [ComImport,Guid("42f85136-db7e-439c-85f1-e4075d135fc8"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IFileDialog
    {
        [PreserveSig] int Show(IntPtr owner);
        void SetFileTypes(uint n,IntPtr types);
        void SetFileTypeIndex(uint i);
        void GetFileTypeIndex(out uint i);
        void Advise(IntPtr events,out uint cookie);
        void Unadvise(uint cookie);
        void SetOptions(uint options);
        void GetOptions(out uint options);
        void SetDefaultFolder(IShellItem item);
        void SetFolder(IShellItem item);
        void GetFolder(out IShellItem item);
        void GetCurrentSelection(out IShellItem item);
        void SetFileName([MarshalAs(UnmanagedType.LPWStr)] string name);
        void GetFileName([MarshalAs(UnmanagedType.LPWStr)] out string name);
        void SetTitle([MarshalAs(UnmanagedType.LPWStr)] string title);
        void SetOkButtonLabel([MarshalAs(UnmanagedType.LPWStr)] string text);
        void SetFileNameLabel([MarshalAs(UnmanagedType.LPWStr)] string text);
        void GetResult(out IShellItem item);
    }
    [ComImport,Guid("43826D1E-E718-42EE-BC55-A1E261C37BFE"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IShellItem
    {
        void BindToHandler(IntPtr context,ref Guid handler,ref Guid iid,out IntPtr result);
        void GetParent(out IShellItem parent);
        void GetDisplayName(uint form,[MarshalAs(UnmanagedType.LPWStr)] out string name);
    }
    internal static string Ask(Window owner,string title)
    {
        var dialog=(IFileDialog)new Dialog();
        uint options;
        dialog.GetOptions(out options);
        dialog.SetOptions(options|0x20|0x40); // folders, on a real disk
        dialog.SetTitle(title);
        if(dialog.Show(new WindowInteropHelper(owner).Handle)!=0) return null;
        IShellItem item;
        dialog.GetResult(out item);
        string path;
        item.GetDisplayName(0x80058000,out path);
        return path;
    }
}
