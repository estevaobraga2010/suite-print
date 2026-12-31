using System;
using System.Diagnostics;
using System.IO;
using System.Threading;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Shell;
using System.Windows.Threading;

enum Page { Language, Terms, Options, Work, Done, Ask, Removing, Removed, Failed }

class SetupWindow : Window
{
    const double Side=372;
    readonly Mark mark=new Mark();
    readonly Grid stage=new Grid();
    readonly Push next=new Push(Look.Accent), back=new Push(Look.Control);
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
    // Choosing the folder happens inside the options page. "here" is null at the disks.
    bool browsing;
    string here;
    StackPanel folders;
    TextBlock place;
    ScrollViewer reel;
    int asked;
    internal bool Working { get { return page==Page.Work || page==Page.Removing; } }
    // The name never breaks in two lines.
    static string T(int i) { return Setup.T(i).Replace(Setup.Product,"Suite\u00a0Print"); }

    internal SetupWindow(Page first)
    {
        Title=Setup.Product+"  ·  "+T(first>=Page.Ask?18:0);
        // Smaller where the screen has no room for it.
        double fit=Math.Min(1,Math.Min((SystemParameters.WorkArea.Width-12)/960,(SystemParameters.WorkArea.Height-12)/600));
        Width=960*fit; Height=600*fit;
        WindowStartupLocation=WindowStartupLocation.CenterScreen;
        ResizeMode=ResizeMode.CanMinimize;
        Background=Look.B(Look.Back);
        UseLayoutRounding=true;
        TextOptions.SetTextRenderingMode(this,TextRenderingMode.Grayscale);
        // The fixed mode smooths letters only sideways, which leaves steps on every
        // curve; this one smooths both ways, like src/text.rs.
        TextOptions.SetTextHintingMode(this,TextHintingMode.Animated);
        FontFamily=Look.Font(Setup.language);
        WindowChrome.SetWindowChrome(this,new WindowChrome { CaptionHeight=54*fit, ResizeBorderThickness=new Thickness(0), GlassFrameThickness=new Thickness(0,0,0,1), CornerRadius=new CornerRadius(0) });

        var root=new Grid { Background=new RadialGradientBrush(Look.C(0x48170f),Look.Back) { Center=new Point(.26,.42), GradientOrigin=new Point(.26,.42), RadiusX=.62, RadiusY=.78 } };
        root.ColumnDefinitions.Add(new ColumnDefinition { Width=new GridLength(Side) });
        root.ColumnDefinitions.Add(new ColumnDefinition());
        Content=new Border { BorderBrush=Look.B(Look.Line), BorderThickness=new Thickness(1), Child=root, Width=960, Height=600, LayoutTransform=new ScaleTransform(fit,fit) };

        // The plates go on under the sheet, which is drawn after them.
        mark.HorizontalAlignment=HorizontalAlignment.Left;
        mark.VerticalAlignment=VerticalAlignment.Center;
        mark.Margin=new Thickness(24,14,0,0);
        Grid.SetColumnSpan(mark,2);
        root.Children.Add(mark);
        var brand=new StackPanel { Orientation=Orientation.Horizontal, HorizontalAlignment=HorizontalAlignment.Left, VerticalAlignment=VerticalAlignment.Top, Margin=new Thickness(28,20,0,0) };
        var name=Look.Text(21,Look.White,true);
        name.Text=Setup.Product;
        var version=Look.Text(14,Look.Muted,false);
        version.Text=Setup.Version;
        version.Margin=new Thickness(10,3,0,0);
        brand.Children.Add(name);
        brand.Children.Add(version);
        root.Children.Add(brand);
        dots.HorizontalAlignment=HorizontalAlignment.Left;
        dots.VerticalAlignment=VerticalAlignment.Bottom;
        dots.Margin=new Thickness(28,0,0,40);
        for(int i=0;i<4;i++) dots.Children.Add(new Border { Width=8, Height=8, CornerRadius=new CornerRadius(4), Margin=new Thickness(0,0,8,0), Background=Look.B(Look.Hover) });
        root.Children.Add(dots);

        var main=new DockPanel { Margin=new Thickness(0,0,24,24) };
        Grid.SetColumn(main,1);
        root.Children.Add(main);
        close=new Corner("M1,1 L11,11 M11,1 L1,11",T(25),true);
        minimize=new Corner("M1,6 L11,6","—",false);
        close.Click+=delegate { Close(); };
        minimize.Click+=delegate { WindowState=WindowState.Minimized; };
        var corners=new StackPanel { Orientation=Orientation.Horizontal, HorizontalAlignment=HorizontalAlignment.Right, VerticalAlignment=VerticalAlignment.Top, Margin=new Thickness(0,10,18,0) };
        corners.Children.Add(minimize);
        corners.Children.Add(close);
        Grid.SetColumn(corners,1);
        root.Children.Add(corners);

        var foot=new DockPanel { Margin=new Thickness(0,16,0,0), LastChildFill=false };
        DockPanel.SetDock(foot,Dock.Bottom);
        DockPanel.SetDock(next,Dock.Right);
        DockPanel.SetDock(back,Dock.Left);
        next.MinWidth=170; back.MinWidth=130;
        next.IsDefault=true;
        foot.Children.Add(next);
        foot.Children.Add(back);
        main.Children.Add(foot);
        stage.ClipToBounds=true;
        main.Children.Add(new Glass(Face.Sheet,Look.Panel,Look.Sheet,stage) { Margin=new Thickness(0,56,0,0) });

        next.Click+=delegate { Forward(); };
        back.Click+=delegate { if(page==Page.Ask) Close(); else if(browsing) Leave(); else Go(page-1); };
        watch.Tick+=delegate { Notice(); };
        PreviewKeyDown+=delegate(object s,KeyEventArgs e) { if(e.Key==Key.Escape) { e.Handled=true; if(browsing) Leave(); else Close(); } };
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
        var box=new DockPanel { Margin=new Thickness(22,22,22,22), LastChildFill=false };
        int title=p==Page.Language?1:p==Page.Terms?6:p==Page.Options?(browsing?36:updating?28:8):p==Page.Work?(updating?32:31):p==Page.Done?(updating?35:13)
            :p==Page.Ask?18:p==Page.Removing?33:p==Page.Removed?34:26;
        Dock_(Say(box,title,28,Look.White,true,8),Dock.Top);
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
            Move.Scroll(scroll);
            scroll.FocusVisualStyle=Look.Focus;
            scroll.Content=text;
            box.Children.Add(accept);
            box.Children.Add(new Glass(Face.Well,Look.Well,Look.Piece,scroll) { Margin=new Thickness(0,8,0,0) });
            box.LastChildFill=true;
        }
        if(p==Page.Options && browsing) Browser(box);
        else if(p==Page.Options)
        {
            Dock_(Say(box,updating?29:9,15,Look.Soft,false,14),Dock.Top);
            var row=Dock_(new DockPanel { Margin=new Thickness(0,0,0,12) },Dock.Top);
            if(!updating)
            {
                var browse=Dock_(new Push(Look.Control) { Margin=new Thickness(10,0,0,0) },Dock.Right);
                browse.Say(T(10));
                row.Children.Add(browse);
                browse.Click+=delegate {
                    browsing=true;
                    here=Nearest(Folder);
                    Show(Page.Options,1);
                };
            }
            var field=(TextBox)Look.Xaml(Field);
            field.Text=Folder;
            field.IsReadOnly=updating;
            field.FocusVisualStyle=null;
            field.CaretBrush=Look.B(Look.White);
            AutomationProperties.SetName(field,T(9));
            var edge=Look.B(Look.Well);
            field.BorderBrush=edge;
            field.GotKeyboardFocus+=delegate { Move.Tint(edge,Look.Accent); };
            field.LostKeyboardFocus+=delegate { Move.Tint(edge,Look.Well); };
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
            percent=Look.Text(92,Look.White,true);
            percent.Text=p==Page.Work?"0%":"";
            Typography(percent);
            foot.Children.Add(percent);
            var track=new Grid { Height=10, Margin=new Thickness(0,8,0,14), Visibility=p==Page.Work?Visibility.Visible:Visibility.Hidden };
            track.Children.Add(new Glass(Face.Well,Look.Well,5,null));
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
        if(p==Page.Options && !browsing || p==Page.Ask || p==Page.Failed || p==Page.Done)
        {
            notice=Look.Text(14,Look.Amber,false);
            notice.Margin=new Thickness(0,16,0,0);
            notice.VerticalAlignment=VerticalAlignment.Top;
            box.Children.Add(Dock_(notice,Dock.Top));
        }
        return box;
    }

    // ---- Choosing the folder

    /// The folder itself, or the closest one above it that exists.
    static string Nearest(string path)
    {
        try { for(path=Path.GetFullPath(path.Trim());path!=null;path=Path.GetDirectoryName(path)) if(Directory.Exists(path)) return path; }
        catch(Exception) {}
        return null;
    }
    /// Of a long path, the end says more.
    static string Tail(string path)
    {
        const int Most=46;
        if(path.Length<=Most) return path;
        int cut=path.IndexOf('\\',path.Length-Most);
        return "…"+path.Substring(cut<0?path.Length-Most:cut);
    }
    void Leave() { browsing=false; asked++; Show(Page.Options,-1); next.Focus(); }
    void Browser(DockPanel box)
    {
        var row=Dock_(new DockPanel { Margin=new Thickness(0,4,0,10) },Dock.Top);
        var up=Dock_(new Push(Look.Control) { Margin=new Thickness(0,0,10,0), Width=50 },Dock.Left);
        AutomationProperties.SetName(up,T(41));
        up.Draw("M8,15 L8,2 M2.5,7.5 L8,2 L13.5,7.5");
        up.Click+=delegate {
            if(here==null) { Refuse(up.Slip); return; }
            Visit(Path.GetDirectoryName(here));
        };
        place=Look.Text(14,Look.Soft,false);
        place.TextWrapping=TextWrapping.NoWrap;
        place.TextTrimming=TextTrimming.CharacterEllipsis;
        place.VerticalAlignment=VerticalAlignment.Center;
        place.Margin=new Thickness(14,0,14,0);
        row.Children.Add(up);
        row.Children.Add(new Glass(Face.Well,Look.Well,Look.Piece,place) { Height=50 });
        box.Children.Add(row);
        folders=new StackPanel { Margin=new Thickness(4) };
        reel=(ScrollViewer)Look.Xaml(Scroll);
        Move.Scroll(reel);
        reel.Focusable=false;
        reel.Content=folders;
        box.Children.Add(new Glass(Face.Well,Look.Well,Look.Piece,reel));
        box.LastChildFill=true;
        Visit(here);
    }
    /// Disks and folders are read outside the window's thread: some disks take seconds to wake.
    void Visit(string path)
    {
        here=path;
        place.Text=path==null?T(40):Tail(path);
        place.ToolTip=path;
        Buttons();
        int turn=++asked;
        var thread=new Thread(delegate() {
            var found=new System.Collections.Generic.List<string>();
            bool failed=false;
            try
            {
                if(path==null)
                {
                    foreach(var d in DriveInfo.GetDrives()) if((d.DriveType==DriveType.Fixed || d.DriveType==DriveType.Removable) && d.IsReady) found.Add(d.Name);
                }
                else foreach(var d in new DirectoryInfo(path).GetDirectories())
                    if((d.Attributes&(FileAttributes.Hidden|FileAttributes.System))==0) found.Add(d.FullName);
            }
            catch(Exception) { failed=true; }
            found.Sort(StringComparer.CurrentCultureIgnoreCase);
            Dispatcher.BeginInvoke(new Action(delegate { if(turn==asked && browsing) List(found,failed); }));
        });
        thread.IsBackground=true;
        thread.Start();
    }
    void List(System.Collections.Generic.List<string> found,bool failed)
    {
        folders.Children.Clear();
        reel.ScrollToTop();
        foreach(string path in found)
        {
            string to=path, name=Path.GetFileName(path);
            var row=new FolderRow(name==""?path:name,name=="");
            row.Click+=delegate { Visit(to); };
            folders.Children.Add(row);
        }
        if(found.Count==0)
        {
            var none=Look.Text(14,failed?Look.Amber:Look.Muted,false);
            none.Text=T(failed?39:38);
            none.Margin=new Thickness(12,10,12,10);
            folders.Children.Add(none);
        }
        Move.From(folders,OpacityProperty,0,1,160,Curve.Out);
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
        box.Children.Add(Dock_(new Glass(Face.Well,Look.Well,Look.Piece,card) { Margin=new Thickness(0,8,0,2) },Dock.Top));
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
        next.Say(T(page==Page.Options?(browsing?37:updating?30:12):page==Page.Done?15:page==Page.Ask?18:page>=Page.Removed?25:3));
        back.Say(T(page==Page.Ask?5:4));
        Fade(next,!Working);
        Fade(back,page==Page.Terms || page==Page.Options || page==Page.Ask);
        Fade(close,!Working);
        bool dim=page==Page.Terms && !Accepted || browsing && here==null;
        if(page==Page.Ask) next.Paint(Look.Red);
        else if(page==Page.Done) next.Paint(Look.Green);
        else if(dim || page>=Page.Removed) next.Paint(Look.Control,dim?Look.Muted:Look.White);
        else next.Paint(Look.Accent);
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
        if(browsing)
        {
            if(here==null) { Refuse(next.Slip); return; }
            Folder=string.Equals(Path.GetFileName(here),Setup.Product,StringComparison.OrdinalIgnoreCase)?here:Path.Combine(here,Setup.Product);
            Error=null;
            mark.Snap();
            Leave();
            return;
        }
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

    const string Field="<TextBox FontSize='14' FontWeight='SemiBold' Foreground='#FFF4EC' SelectionBrush='#FF7E1F' Height='50' VerticalContentAlignment='Center'>"
        +"<TextBox.Template><ControlTemplate TargetType='TextBox'><Border Background='#0B0203' BorderBrush='{TemplateBinding BorderBrush}' BorderThickness='2' CornerRadius='14' Padding='10,0'>"
        +"<ScrollViewer x:Name='PART_ContentHost' VerticalAlignment='Center' Focusable='False'/></Border></ControlTemplate></TextBox.Template></TextBox>";
    const string Scroll="<ScrollViewer VerticalScrollBarVisibility='Auto' Focusable='True'><ScrollViewer.Resources><Style TargetType='ScrollBar'><Setter Property='Width' Value='14'/><Setter Property='MinWidth' Value='14'/>"
        +"<Setter Property='Template'><Setter.Value><ControlTemplate TargetType='ScrollBar'><Border Background='Transparent' Padding='4,10'><Track x:Name='PART_Track' IsDirectionReversed='True'>"
        +"<Track.DecreaseRepeatButton><RepeatButton Command='ScrollBar.PageUpCommand' Opacity='0' Focusable='False'/></Track.DecreaseRepeatButton>"
        +"<Track.IncreaseRepeatButton><RepeatButton Command='ScrollBar.PageDownCommand' Opacity='0' Focusable='False'/></Track.IncreaseRepeatButton>"
        +"<Track.Thumb><Thumb><Thumb.Template><ControlTemplate TargetType='Thumb'><Border x:Name='grip' CornerRadius='3' Background='#8A6558'/>"
        +"<ControlTemplate.Triggers><Trigger Property='IsMouseOver' Value='True'><Setter TargetName='grip' Property='Background' Value='#D0A695'/></Trigger></ControlTemplate.Triggers></ControlTemplate></Thumb.Template></Thumb></Track.Thumb>"
        +"</Track></Border></ControlTemplate></Setter.Value></Setter></Style></ScrollViewer.Resources></ScrollViewer>";
}

/// Something nobody foresaw. In the looks of the rest, and only in a box of Windows
/// if WPF itself is what failed.
class Trouble : Window
{
    Trouble(string why)
    {
        Title=Setup.Product;
        Width=460; SizeToContent=SizeToContent.Height;
        WindowStartupLocation=WindowStartupLocation.CenterScreen;
        ResizeMode=ResizeMode.NoResize;
        Background=Look.B(Look.Back);
        UseLayoutRounding=true;
        TextOptions.SetTextRenderingMode(this,TextRenderingMode.Grayscale);
        TextOptions.SetTextHintingMode(this,TextHintingMode.Animated);
        FontFamily=Look.Font(Setup.language);
        WindowChrome.SetWindowChrome(this,new WindowChrome { CaptionHeight=60, ResizeBorderThickness=new Thickness(0), GlassFrameThickness=new Thickness(0,0,0,1), CornerRadius=new CornerRadius(0) });
        var box=new StackPanel { Margin=new Thickness(26,24,26,22) };
        var head=Look.Text(20,Look.White,true);
        head.Text=Setup.T(26);
        head.Margin=new Thickness(0,0,0,10);
        var body=Look.Text(14,Look.Amber,false);
        body.Text=why;
        body.Margin=new Thickness(0,0,0,22);
        var ok=new Push(Look.Accent) { MinWidth=130, HorizontalAlignment=HorizontalAlignment.Right, IsDefault=true, IsCancel=true };
        ok.Say(Setup.T(25));
        ok.Click+=delegate { Close(); };
        box.Children.Add(head);
        box.Children.Add(body);
        box.Children.Add(ok);
        var at=new TranslateTransform();
        box.RenderTransform=at;
        Content=new Border { BorderBrush=Look.B(Look.Line), BorderThickness=new Thickness(1), Child=new Glass(Face.Sheet,Look.Panel,0,box) };
        Move.From(at,TranslateTransform.YProperty,10,0,230,Curve.Out);
        Move.From(box,OpacityProperty,0,1,200,Curve.Out);
        Loaded+=delegate { ok.Focus(); };
    }
    internal static void Tell(string why)
    {
        try { new Trouble(why).ShowDialog(); }
        catch(Exception) { MessageBox.Show(Setup.T(26)+"\n"+why,Setup.Product); }
    }
    /// Without waiting for an answer, for the image tests.
    internal static Window Open(string why) { return new Trouble(why); }
}
