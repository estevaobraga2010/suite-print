using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
// Shows the real window outside the screen and photographs it.
class WizardTest
{
    const string Shots=@"target\qa\setup";
    static void Save(Window w,string name)
    {
        var root=(FrameworkElement)w.Content;
        var shot=new RenderTargetBitmap((int)root.ActualWidth,(int)root.ActualHeight,96,96,PixelFormats.Pbgra32);
        var black=new DrawingVisual();
        using(var dc=black.RenderOpen()) dc.DrawRectangle(Brushes.Black,null,new Rect(0,0,root.ActualWidth,root.ActualHeight));
        shot.Render(black);
        shot.Render(root);
        var png=new PngBitmapEncoder();
        png.Frames.Add(BitmapFrame.Create(shot));
        using(var f=File.Create(Path.Combine(Shots,name+".png"))) png.Save(f);
    }
    static void Wait(int ms)
    {
        var frame=new DispatcherFrame();
        var t=new DispatcherTimer(DispatcherPriority.Background) { Interval=TimeSpan.FromMilliseconds(ms) };
        t.Tick+=delegate { t.Stop(); frame.Continue=false; };
        t.Start();
        Dispatcher.PushFrame(frame);
    }
    static SetupWindow Open(Page p)
    {
        var w=new SetupWindow(p) { WindowStartupLocation=WindowStartupLocation.Manual, Left=-4000, Top=0, ShowActivated=false, ShowInTaskbar=false };
        w.Show();
        Wait(60);
        return w;
    }
    static T Field<T>(object o,string name) { return (T)o.GetType().GetField(name,BindingFlags.NonPublic|BindingFlags.Instance).GetValue(o); }
    static IEnumerable<DependencyObject> Tree(DependencyObject o)
    {
        yield return o;
        for(int i=0;i<VisualTreeHelper.GetChildrenCount(o);i++) foreach(var c in Tree(VisualTreeHelper.GetChild(o,i))) yield return c;
    }
    static int bad;
    /// Everything must fit: nothing past the panel, no words wider than their button.
    static void Fits(SetupWindow w,string name)
    {
        w.UpdateLayout();
        var page=Field<Panel>(w,"shown");
        var body=(FrameworkElement)VisualTreeHelper.GetParent(page);
        foreach(var text in Tree(w).OfType<TextBlock>().Where(t=>t.IsVisible && t.Text.Trim()!=""))
        {
            bool inPage=text.IsDescendantOf(page), scrolls=false;
            for(DependencyObject o=text;o!=null;o=VisualTreeHelper.GetParent(o)) scrolls|=o is ScrollViewer;
            if(scrolls) continue;
            var free=new TextBlock { Text=text.Text, FontFamily=text.FontFamily, FontSize=text.FontSize, FontWeight=text.FontWeight, TextWrapping=text.TextWrapping, LineHeight=text.LineHeight };
            free.Measure(new Size(text.TextWrapping==TextWrapping.NoWrap?double.PositiveInfinity:text.ActualWidth+1,double.PositiveInfinity));
            bool cut=text.TextTrimming==TextTrimming.None && (free.DesiredSize.Width>text.ActualWidth+2 || free.DesiredSize.Height>text.ActualHeight+2);
            if(inPage) cut|=text.TranslatePoint(new Point(0,text.ActualHeight),body).Y>body.ActualHeight-12;
            if(cut) { bad++; Console.WriteLine("CUT "+name+": "+text.Text); }
        }
        // Pieces docked at the top and at the bottom must not meet.
        var parts=page.Children.OfType<FrameworkElement>().Where(c=>c.ActualHeight>0).Select(c=>new Rect(c.TranslatePoint(new Point(),page),c.RenderSize)).ToList();
        for(int i=0;i<parts.Count;i++) for(int j=0;j<i;j++)
        {
            var both=Rect.Intersect(parts[i],parts[j]);
            if(!both.IsEmpty && both.Height>1 && both.Width>1) { bad++; Console.WriteLine("OVERLAP "+name+" "+i+" "+j); }
        }
    }
    [STAThread] static int Main(string[] args)
    {
        Directory.CreateDirectory(Shots);
        new Application { ShutdownMode=ShutdownMode.OnExplicitShutdown };
        string dir=Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"Wizard-"+Guid.NewGuid().ToString("N"));
        if(args[0]=="pages") Pages(); else Moving(dir);
        Console.WriteLine(bad==0?"OK wizard "+args[0]:"FAILED "+bad);
        return bad==0?0:1;
    }
    static void Pages()
    {
        Move.Instant=true;
        for(int lang=0;lang<5;lang++)
        {
            Setup.language=lang;
            var t=Trouble.Open("Access to the path is denied.");
            t.WindowStartupLocation=WindowStartupLocation.Manual; t.Left=-4000; t.Top=0; t.ShowActivated=false; t.ShowInTaskbar=false;
            t.Show();
            Wait(40);
            Save(t,"trouble-"+lang);
            t.Close();
        }
        for(int lang=0;lang<5;lang++)
        {
            Setup.language=lang;
            var w=Open(Page.Language);
            for(Page p=Page.Language;p<=Page.Failed;p++)
            {
                if(p==Page.Ask) { w.Close(); w=Open(p); }
                else if(p!=Page.Language)
                {
                    // As the real flow leaves the mark on these pages.
                    var mark=Field<Mark>(w,"mark");
                    if(p==Page.Work) { mark.Work(Look.Accent); mark.Progress(.64,1); }
                    if(p==Page.Done) mark.Finish(Look.Green);
                    w.Go(p);
                    if(p==Page.Work) typeof(SetupWindow).GetMethod("Report",BindingFlags.NonPublic|BindingFlags.Instance).Invoke(w,new object[]{.64,"ffmpeg.exe"});
                }
                Wait(30);
                Fits(w,p+"-"+lang);
                Save(w,(int)p+"-"+p+"-"+lang);
                if(p==Page.Options)
                {
                    foreach(int error in new[]{16,17,22})
                    {
                        w.Error=Setup.T(error);
                        w.Go(Page.Options);
                        Wait(20);
                        Fits(w,"error "+error+"-"+lang);
                    }
                    Save(w,"2-Error-"+lang);
                    w.Error=null;
                    w.Go(Page.Options);
                    Browse(w,lang);
                }
            }
            w.Close();
        }
    }
    /// The folder chooser, inside the options page, over folders made here.
    static void Browse(SetupWindow w,int lang)
    {
        string root=Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"Browse-"+Guid.NewGuid().ToString("N"));
        for(int i=0;i<12;i++) Directory.CreateDirectory(Path.Combine(root,"Pasta "+i.ToString("00")));
        Action check=delegate { Wait(250); Fits(w,"browse-"+lang); };
        Func<string,FolderRow> row=name=>Tree(w).OfType<FolderRow>().First(r=>System.Windows.Automation.AutomationProperties.GetName(r)==name);
        Func<Push> up=()=>Tree(Field<Panel>(w,"shown")).OfType<Push>().First();
        string first=w.Folder;
        w.Folder=Path.Combine(root,"nova","Suite Print");
        w.Go(Page.Options);
        Tree(Field<Panel>(w,"shown")).OfType<Push>().First().RaiseEvent(Click());
        check();
        // The nearest folder that exists, with its folders.
        if(Field<string>(w,"here")!=root || Tree(w).OfType<FolderRow>().Count()!=12) { bad++; Console.WriteLine("browse: wrong start "+Field<string>(w,"here")); }
        Save(w,"2-Browse-"+lang);
        row("Pasta 03").RaiseEvent(Click());
        check();
        Save(w,"2-Browse-empty-"+lang);
        if(Field<string>(w,"here")!=Path.Combine(root,"Pasta 03")) { bad++; Console.WriteLine("browse: did not enter"); }
        // Up to the disks, where nothing can be chosen.
        for(int i=0;i<30 && Field<string>(w,"here")!=null;i++) { up().RaiseEvent(Click()); Wait(20); }
        check();
        Save(w,"2-Browse-disks-"+lang);
        w.Forward();
        if(!Field<bool>(w,"browsing") || Field<string>(w,"here")!=null || !Tree(w).OfType<FolderRow>().Any()) { bad++; Console.WriteLine("browse: disks"); }
        Tree(w).OfType<FolderRow>().First().RaiseEvent(Click());
        Wait(250);
        w.Forward();
        Wait(40);
        if(Field<bool>(w,"browsing") || w.Folder.Length!=14 || !w.Folder.EndsWith(@":\Suite Print")) { bad++; Console.WriteLine("browse: chose "+w.Folder); }
        w.Folder=first;
        w.Go(Page.Options);
        Wait(30);
        Directory.Delete(root,true);
    }
    static RoutedEventArgs Click() { return new RoutedEventArgs(System.Windows.Controls.Primitives.ButtonBase.ClickEvent); }
    static void Moving(string dir)
    {
        Setup.language=1;
        Move.Reduced=false;
        var times=new List<double>();
        var last=TimeSpan.Zero;
        var phase="";
        var slow=new Dictionary<string,List<double>>();
        CompositionTarget.Rendering+=delegate(object s,EventArgs e) {
            var now=((RenderingEventArgs)e).RenderingTime;
            if(now==last) return;
            if(last!=TimeSpan.Zero && phase!="") { if(!slow.ContainsKey(phase)) slow[phase]=new List<double>(); slow[phase].Add((now-last).TotalMilliseconds); }
            last=now;
        };
        var w=Open(Page.Language);
        for(int i=0;i<5;i++) { Save(w,"motion-enter-"+i); Wait(120); }
        Wait(500);
        phase="pages";
        w.Forward(); Wait(400);
        // Without accepting, it must refuse.
        w.Forward(); Wait(400);
        if(Field<Page>(w,"page")!=Page.Terms) { bad++; Console.WriteLine("went on without the terms"); }
        Field<Toggle>(w,"accept").IsChecked=true; Wait(300);
        w.Forward(); Wait(400);
        phase="";
        w.Folder="nada"; w.Forward(); Wait(60);
        if(Field<Page>(w,"page")!=Page.Options || w.Error==null) { bad++; Console.WriteLine("accepted a bad folder"); }
        w.Folder=dir; w.Desktop=false; w.Error=null; w.Launch=false;
        phase="installing";
        var begun=DateTime.Now;
        w.Forward();
        w.Close(); // Must not close now.
        int n=0;
        while(w.Working && (DateTime.Now-begun).TotalSeconds<60) { Wait(150); if(n<30 && n%4==0) { phase=""; Save(w,"motion-work-"+n/4); phase="installing"; } n++; }
        Console.WriteLine("installed in "+(int)(DateTime.Now-begun).TotalMilliseconds+" ms");
        phase="done"; // The celebration
        Wait(900);
        phase="";
        if(Field<Page>(w,"page")!=Page.Done || !File.Exists(Path.Combine(dir,Setup.Exe))) { bad++; Console.WriteLine("not installed: "+w.Error); }
        Save(w,"motion-done");
        foreach(var p in slow) { p.Value.Sort(); Console.WriteLine(p.Key+": "+p.Value.Count+" frames, median "+p.Value[p.Value.Count/2].ToString("0.0")+" ms, 95% "+p.Value[p.Value.Count*95/100].ToString("0.0")+" ms, worst "+p.Value[p.Value.Count-1].ToString("0.0")+" ms"); }
        w.Close();
        // The same installer again: now it updates.
        Move.Instant=true;
        for(int lang=4;lang>=0;lang--)
        {
            Setup.language=lang;
            w=Open(Page.Options);
            Fits(w,"update-"+lang);
            Save(w,"2-Update-"+lang);
            if(lang>0) w.Close();
        }
        Move.Instant=false;
        w.Launch=false;
        w.Forward();
        for(int i=0;i<200 && w.Working;i++) Wait(100);
        Wait(700);
        Save(w,"motion-updated");
        if(Field<Page>(w,"page")!=Page.Done || Field<TextBlock>(w,"notice").Text!="") { bad++; Console.WriteLine("not updated: "+w.Error); }
        w.Close();
        // And out again, by the page the remover shows.
        w=Open(Page.Removing);
        for(int i=0;i<100 && Field<Page>(w,"page")==Page.Removing;i++) Wait(100);
        Wait(500);
        Save(w,"motion-removed");
        if(Field<Page>(w,"page")!=Page.Removed || Directory.Exists(dir) || Setup.Updating) { bad++; Console.WriteLine("not removed: "+w.Error); }
        w.Close();
    }
}
