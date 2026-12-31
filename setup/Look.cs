using System;
using System.Collections.Generic;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Shapes;

// Same palette as src/ui.rs and same curves as src/motion.rs.
static class Look
{
    // Row is a part raised from Panel; Well is a recess in it. Accent is the cream of
    // every action, with Ink over it; Hold marks what has the keyboard.
    internal static readonly Color Back=C(0x0e0403), Panel=C(0x240d08), Row=C(0x331a14), Well=C(0x0b0203), Control=C(0x3c2621), Hover=C(0x52392f),
        Line=C(0x40251d), White=C(0xfff4ec), Soft=C(0xf6cdbb), Muted=C(0xd0a695), Faint=C(0x8a6558), Ink=C(0x210703),
        Accent=C(0xfff4ec), Hold=C(0xff7e1f), Red=C(0xe5233b), Green=C(0x4fe3a0), Amber=C(0xffd05c);
    // One radius for each kind of piece, as in the app: sheets, controls, and what is
    // inside a control.
    internal const double Sheet=36, Piece=14, Key=10;
    internal static Color C(int rgb) { return Color.FromRgb((byte)(rgb>>16),(byte)(rgb>>8),(byte)rgb); }
    internal static SolidColorBrush B(Color c) { return new SolidColorBrush(c); }
    internal static FontFamily Font(int language)
    {
        string more=language==3?"Microsoft YaHei UI":language==4?"Yu Gothic UI":"Segoe UI";
        return new FontFamily(new Uri("pack://application:,,,/"),"./fonts/#Wix Madefor Display, "+more);
    }
    const string Ns=" xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml' ";
    internal static object Xaml(string text)
    {
        int at=text.IndexOfAny(new[]{' ','>'});
        return XamlReader.Parse(text.Insert(at,Ns));
    }
    // Controls keep their keyboard and accessibility behaviour; only the looks are ours.
    internal static ControlTemplate Bare(string type) { return (ControlTemplate)Xaml("<ControlTemplate TargetType='"+type+"'><ContentPresenter/></ControlTemplate>"); }
    internal static readonly Style Focus=Ring(13), RowFocus=Ring(17);
    static Style Ring(int radius)
    {
        return (Style)Xaml("<Style><Setter Property='Control.Template'><Setter.Value><ControlTemplate><Rectangle Margin='-3' RadiusX='"+radius+"' RadiusY='"+radius
            +"' Stroke='#FF7E1F' StrokeThickness='2'/></ControlTemplate></Setter.Value></Setter></Style>");
    }
    internal static TextBlock Text(double size,Color color,bool bold)
    {
        return new TextBlock { FontSize=size, Foreground=B(color), FontWeight=bold?FontWeights.ExtraBold:FontWeights.SemiBold,
            TextWrapping=TextWrapping.Wrap, VerticalAlignment=VerticalAlignment.Center };
    }
}

// The surfaces of src/vidro.rs: a fluted sheet lit from the side of the plates, and
// flat pieces on it. Nothing shines outwards.
enum Face { Sheet, Raised, Well, Fill }
class Glass : Grid
{
    readonly double radius;
    readonly bool sheet;
    readonly SolidColorBrush face=Look.B(Look.Panel), over=Look.B(White(0));
    static readonly Brush Glow=Frozen(new RadialGradientBrush(Color.FromArgb(150,0xc4,0x32,0x12),Color.FromArgb(0,0xc4,0x32,0x12)) { Center=new Point(0,.46), GradientOrigin=new Point(0,.46), RadiusX=.42, RadiusY=.40 }),
        Flutes=Frozen(new LinearGradientBrush(new GradientStopCollection { new GradientStop(White(.05),0), new GradientStop(White(0),.45), new GradientStop(Color.FromArgb(66,0,0,0),1) },
            new Point(0,0),new Point(22,0)) { MappingMode=BrushMappingMode.Absolute, SpreadMethod=GradientSpreadMethod.Repeat }),
        Edge=Frozen(new LinearGradientBrush(Color.FromArgb(190,0xff,0xe0,0xcf),Color.FromArgb(64,0xff,0xe0,0xcf),new Point(.1,0),new Point(.6,1)));
    internal Glass(Face kind,Color tone,double radius,UIElement child)
    {
        this.radius=radius;
        sheet=kind==Face.Sheet;
        Paint(kind,tone,0);
        if(child!=null) Children.Add(child);
    }
    static Brush Frozen(Brush b) { b.Freeze(); return b; }
    static Color White(double alpha) { return Color.FromArgb((byte)(alpha*255+.5),255,255,255); }
    /// What it is made of, now; a control changes from one to another.
    internal void Paint(Face kind,Color tone,int ms)
    {
        Color to=kind==Face.Sheet?Look.C(0x170605):kind==Face.Raised?Look.Control:kind==Face.Well?Look.Well:tone;
        if(ms==0) face.Color=to; else Move.Tint(face,to,ms);
    }
    /// A little more light while the mouse is over it.
    internal void Warm(bool on) { Move.Tint(over,White(on?.10:0),on?120:160); }
    protected override void OnRender(DrawingContext dc)
    {
        double w=ActualWidth, h=ActualHeight;
        if(w<2 || h<2) return;
        double r=Math.Min(radius,Math.Min(w,h)/2);
        var all=new Rect(0,0,w,h);
        dc.DrawRoundedRectangle(face,null,all,r,r);
        if(!sheet) { dc.DrawRoundedRectangle(over,null,all,r,r); return; }
        dc.DrawRoundedRectangle(Glow,null,all,r,r);
        dc.DrawRoundedRectangle(Flutes,null,all,r,r);
        if(r>0) dc.DrawRoundedRectangle(null,new Pen(Edge,1.2),new Rect(.6,.6,w-1.2,h-1.2),r-.6,r-.6);
    }
}

enum Curve { Ease, Out, InOut, Back }
class Bezier : EasingFunctionBase
{
    readonly Curve curve;
    internal Bezier(Curve curve) { this.curve=curve; EasingMode=EasingMode.EaseIn; }
    protected override Freezable CreateInstanceCore() { return new Bezier(curve); }
    static double Axis(double a,double b,double s) { double n=1-s; return 3*n*n*s*a+3*n*s*s*b+s*s*s; }
    protected override double EaseInCore(double t)
    {
        double x1=.25,y1=.1,x2=.25,y2=1;
        if(curve==Curve.Out) { x1=.23; y1=1; x2=.32; }
        if(curve==Curve.InOut) { x1=.77; y1=0; x2=.175; }
        if(curve==Curve.Back) { x1=.34; y1=1.56; x2=.64; }
        if(t<=0||t>=1) return Math.Max(0,Math.Min(1,t));
        double low=0,high=1;
        for(int i=0;i<18;i++) { double mid=(low+high)/2; if(Axis(x1,x2,mid)<t) low=mid; else high=mid; }
        return Axis(y1,y2,(low+high)/2);
    }
}

// Transitions: a new target continues from the current value, never from the start.
static class Move
{
    /// Final values at once. Used by the image tests.
    internal static bool Instant=false;
    /// Windows setting "show animations" is off: keep fades and colours, drop movement.
    internal static bool Reduced=!SystemParameters.ClientAreaAnimation;
    static bool Still(DependencyObject o) { return Instant || Reduced && o is Transform; }
    static void Start(DependencyObject o,DependencyProperty p,object to,AnimationTimeline a,int delay,Action done)
    {
        var target=(IAnimatable)o;
        if(Still(o))
        {
            target.BeginAnimation(p,null);
            o.SetValue(p,to);
            if(done!=null) done();
            return;
        }
        if(delay>0) a.BeginTime=TimeSpan.FromMilliseconds(delay);
        if(done!=null) a.Completed+=delegate { done(); };
        target.BeginAnimation(p,a);
    }
    internal static void To(DependencyObject o,DependencyProperty p,double to,int ms,Curve curve,int delay=0,Action done=null)
    {
        Start(o,p,to,new DoubleAnimation(to,TimeSpan.FromMilliseconds(ms)) { EasingFunction=new Bezier(curve) },delay,done);
    }
    /// Starts somewhere else, and waits there while delayed.
    internal static void From(DependencyObject o,DependencyProperty p,double from,double to,int ms,Curve curve,int delay=0)
    {
        ((IAnimatable)o).BeginAnimation(p,null);
        o.SetValue(p,from);
        To(o,p,to,ms,curve,delay);
    }
    internal static void Tint(SolidColorBrush brush,Color to,int ms=160)
    {
        Start(brush,SolidColorBrush.ColorProperty,to,new ColorAnimation(to,TimeSpan.FromMilliseconds(ms)) { EasingFunction=new Bezier(Curve.Ease) },0,null);
    }
    internal static void Tint(GradientStop stop,Color to,int ms)
    {
        Start(stop,GradientStop.ColorProperty,to,new ColorAnimation(to,TimeSpan.FromMilliseconds(ms)) { EasingFunction=new Bezier(Curve.Ease) },0,null);
    }
    /// The wheel moves the content like the rest of the window: it leaves at once and
    /// slows into place. More turns of the wheel only push the end further.
    internal static void Scroll(ScrollViewer view)
    {
        double at=0, to=0;
        bool moving=false;
        TimeSpan last=TimeSpan.Zero;
        EventHandler step=null;
        Action stop=delegate { if(moving) CompositionTarget.Rendering-=step; moving=false; };
        step=delegate(object o,EventArgs e) {
            TimeSpan now=((RenderingEventArgs)e).RenderingTime;
            if(now==last) return;
            double dt=last==TimeSpan.Zero?.016:Math.Min(.05,(now-last).TotalSeconds);
            last=now;
            // Something else moved it, such as a new list going to the top.
            if(Math.Abs(view.VerticalOffset-at)>1) { stop(); return; }
            at+=(to-at)*(1-Math.Exp(-dt*15));
            if(Math.Abs(to-at)<.3) { at=to; stop(); }
            view.ScrollToVerticalOffset(at);
        };
        view.PreviewMouseWheel+=delegate(object o,MouseWheelEventArgs e) {
            e.Handled=true;
            if(!moving) at=to=view.VerticalOffset;
            to=Math.Max(0,Math.Min(view.ScrollableHeight,to-e.Delta*.75));
            if(Instant || Reduced) { view.ScrollToVerticalOffset(to); return; }
            if(moving || to==at) return;
            moving=true;
            last=TimeSpan.Zero;
            CompositionTarget.Rendering+=step;
        };
        // Whoever takes the bar or the keyboard is in charge.
        view.PreviewMouseDown+=delegate { stop(); };
        view.PreviewKeyDown+=delegate { stop(); };
        view.Unloaded+=delegate { stop(); };
    }
    /// The app's "not possible": a short, fading shake.
    internal static void Shake(TranslateTransform t)
    {
        if(Still(t)) return;
        var a=new DoubleAnimationUsingKeyFrames { Duration=TimeSpan.FromMilliseconds(320), FillBehavior=FillBehavior.Stop };
        double[] at={-7,6,-4,3,-1,0};
        for(int i=0;i<at.Length;i++) a.KeyFrames.Add(new EasingDoubleKeyFrame(at[i],KeyTime.FromPercent((i+1.0)/at.Length),new Bezier(Curve.Ease)));
        t.BeginAnimation(TranslateTransform.XProperty,a);
    }
    /// Old words out, new words in.
    internal static void Words(TextBlock block,string text)
    {
        if(block.Text==text) return;
        if(Instant || block.Text=="") { block.Text=text; return; }
        block.Tag=text;
        To(block,UIElement.OpacityProperty,0,80,Curve.Out,0,delegate {
            block.Text=(string)block.Tag;
            To(block,UIElement.OpacityProperty,1,160,Curve.Out);
        });
    }
}

// Sinks a little while pressed, like every control of the app.
class Sink
{
    readonly ScaleTransform scale=new ScaleTransform(1,1);
    internal Sink(ButtonBase owner,UIElement face,double depth)
    {
        face.RenderTransform=scale;
        face.RenderTransformOrigin=new Point(.5,.5);
        System.ComponentModel.DependencyPropertyDescriptor.FromProperty(ButtonBase.IsPressedProperty,typeof(ButtonBase)).AddValueChanged(owner,delegate {
            double to=owner.IsPressed?depth:1;
            int ms=owner.IsPressed?90:180;
            Move.To(scale,ScaleTransform.ScaleXProperty,to,ms,Curve.Out);
            Move.To(scale,ScaleTransform.ScaleYProperty,to,ms,Curve.Out);
        });
    }
}

class Push : Button
{
    internal readonly TextBlock Words=Look.Text(17,Look.White,true);
    readonly SolidColorBrush ink;
    readonly Glass face;
    internal readonly TranslateTransform Slip=new TranslateTransform();
    internal Push(Color tone)
    {
        ink=(SolidColorBrush)Words.Foreground;
        Template=Look.Bare("Button");
        FocusVisualStyle=Look.RowFocus;
        Cursor=Cursors.Hand;
        Height=50;
        RenderTransform=Slip;
        ink.Color=On(tone);
        Words.TextWrapping=TextWrapping.NoWrap;
        Words.HorizontalAlignment=HorizontalAlignment.Center;
        Words.Margin=new Thickness(22,0,22,0);
        face=new Glass(Made(tone),tone,Look.Piece,Words);
        Content=face;
        new Sink(this,face,.97);
        MouseEnter+=delegate { face.Warm(true); };
        MouseLeave+=delegate { face.Warm(false); };
    }
    /// Quiet buttons are raised from the sheet; the others are filled with their colour.
    /// Dark words on the light colours.
    internal static Color On(Color tone) { return tone==Look.Control||tone==Look.Red?Look.White:Look.Ink; }
    static Face Made(Color tone) { return tone==Look.Control?Face.Raised:Face.Fill; }
    internal void Paint(Color tone) { Paint(tone,On(tone)); }
    internal void Paint(Color tone,Color text)
    {
        face.Paint(Made(tone),tone,220);
        Move.Tint(ink,text,220);
    }
    internal void Say(string text) { AutomationProperties.SetName(this,text); Move.Words(Words,text); }
    /// A drawing in the place of the words.
    internal void Draw(string shape)
    {
        face.Children.Clear();
        face.Children.Add(new Path { Data=Geometry.Parse(shape), Stroke=ink, StrokeThickness=2, StrokeStartLineCap=PenLineCap.Round, StrokeEndLineCap=PenLineCap.Round,
            StrokeLineJoin=PenLineJoin.Round, HorizontalAlignment=HorizontalAlignment.Center, VerticalAlignment=VerticalAlignment.Center });
    }
}

// A folder or a disk in the list of the options page.
class FolderRow : Button
{
    internal FolderRow(string name,bool disk)
    {
        Template=Look.Bare("Button");
        FocusVisualStyle=Look.Focus;
        Cursor=Cursors.Hand;
        AutomationProperties.SetName(this,name);
        SolidColorBrush fill=Look.B(Color.FromArgb(0,0x3c,0x26,0x21)), ink=Look.B(Look.Soft);
        var words=Look.Text(15,Look.Soft,false);
        words.Foreground=ink;
        words.Text=name;
        words.TextWrapping=TextWrapping.NoWrap;
        words.TextTrimming=TextTrimming.CharacterEllipsis;
        words.VerticalAlignment=VerticalAlignment.Center;
        var icon=new Path { Data=Geometry.Parse(disk?"M1,3 L17,3 L17,13 L1,13 Z M4,9.5 L9,9.5 M13,9.5 L13.2,9.5":"M1,13.5 L1,2 L6.5,2 L8.5,4.5 L17,4.5 L17,13.5 Z"), Stroke=Look.B(C2), StrokeThickness=1.8,
            StrokeStartLineCap=PenLineCap.Round, StrokeEndLineCap=PenLineCap.Round, StrokeLineJoin=PenLineJoin.Round, VerticalAlignment=VerticalAlignment.Center, Margin=new Thickness(12,0,12,0) };
        var dock=new DockPanel();
        DockPanel.SetDock(icon,Dock.Left);
        dock.Children.Add(icon);
        dock.Children.Add(words);
        var face=new Border { Background=fill, CornerRadius=new CornerRadius(Look.Key), Height=40, Child=dock };
        Content=face;
        new Sink(this,face,.985);
        MouseEnter+=delegate { Move.Tint(fill,Look.Control,100); Move.Tint(ink,Look.White,100); };
        MouseLeave+=delegate { Move.Tint(fill,Color.FromArgb(0,0x3c,0x26,0x21)); Move.Tint(ink,Look.Soft); };
    }
    static readonly Color C2=Look.Hold;
}

// Minimize and close, drawn.
class Corner : Button
{
    internal Corner(string shape,string name,bool danger)
    {
        Template=Look.Bare("Button");
        FocusVisualStyle=Look.Focus;
        Width=46; Height=36;
        IsTabStop=false;
        AutomationProperties.SetName(this,name);
        System.Windows.Shell.WindowChrome.SetIsHitTestVisibleInChrome(this,true);
        Color none=Color.FromArgb(0,0x3c,0x26,0x21);
        SolidColorBrush fill=Look.B(none), ink=Look.B(Look.White);
        Content=new Border { Background=fill, CornerRadius=new CornerRadius(Look.Key), Child=new Path { Data=Geometry.Parse(shape), Stroke=ink, StrokeThickness=2,
            StrokeStartLineCap=PenLineCap.Round, StrokeEndLineCap=PenLineCap.Round, Width=12, Height=12,
            HorizontalAlignment=HorizontalAlignment.Center, VerticalAlignment=VerticalAlignment.Center } };
        MouseEnter+=delegate { Move.Tint(fill,danger?Look.Red:Look.Control,100); };
        MouseLeave+=delegate { Move.Tint(fill,none); };
    }
}

// A whole row that turns something on: a switch, or a box with a tick.
class Toggle : CheckBox
{
    internal readonly TextBlock Words=Look.Text(15,Look.White,false);
    internal readonly TranslateTransform Slip=new TranslateTransform();
    internal Toggle(bool tick)
    {
        Template=Look.Bare("CheckBox");
        FocusVisualStyle=tick?Look.Focus:Look.RowFocus;
        Cursor=Cursors.Hand;
        RenderTransform=Slip;
        var dock=new DockPanel();
        FrameworkElement mark;
        Glass pane;
        Action<bool> show;
        if(tick)
        {
            var line=new Path { Data=Geometry.Parse("M5.5,12.5 L10,17 L18.5,7.5"), Stroke=Look.B(Look.Ink), StrokeThickness=2.8,
                StrokeStartLineCap=PenLineCap.Round, StrokeEndLineCap=PenLineCap.Round, StrokeLineJoin=PenLineJoin.Round,
                StrokeDashArray=new DoubleCollection(new[]{7.0,7}), StrokeDashOffset=7, Opacity=0 };
            mark=pane=new Glass(Face.Fill,Look.Hover,8,line) { Width=24, Height=24, Margin=new Thickness(0,0,14,0) };
            DockPanel.SetDock(mark,Dock.Left);
            show=delegate(bool on) {
                Move.To(line,UIElement.OpacityProperty,on?1:0,on?60:120,Curve.Out);
                Move.To(line,Shape.StrokeDashOffsetProperty,on?0:7,on?240:120,Curve.Out);
            };
        }
        else
        {
            var at=new TranslateTransform();
            var tone=Look.B(Look.White);
            var knob=new Border { Width=22, Height=22, CornerRadius=new CornerRadius(11), Background=tone, HorizontalAlignment=HorizontalAlignment.Left, Margin=new Thickness(3,0,0,0), RenderTransform=at };
            mark=pane=new Glass(Face.Fill,Look.Hover,Look.Piece,knob) { Width=50, Height=28, Margin=new Thickness(14,0,0,0) };
            DockPanel.SetDock(mark,Dock.Right);
            show=delegate(bool on) { Move.To(at,TranslateTransform.XProperty,on?22:0,200,Curve.Out); Move.Tint(tone,on?Look.Ink:Look.White,160); };
        }
        mark.VerticalAlignment=VerticalAlignment.Center;
        dock.Children.Add(mark);
        dock.Children.Add(Words);
        dock.Margin=new Thickness(16,0,16,0);
        var face=new Glass(Face.Raised,Look.Row,Look.Piece,dock) { MinHeight=56 };
        Content=face;
        new Sink(this,face,.985);
        RoutedEventHandler change=delegate {
            bool on=IsChecked==true;
            pane.Paint(Face.Fill,on?Look.Accent:Look.Hover,160);
            show(on);
        };
        Checked+=change;
        Unchecked+=change;
        MouseEnter+=delegate { face.Warm(true); };
        MouseLeave+=delegate { face.Warm(false); };
    }
    internal void Say(string text) { AutomationProperties.SetName(this,text); Move.Words(Words,text); }
}

// One of a few choices; the light bar slides to the chosen one.
class Choices : Grid
{
    const double Step=50;
    internal event Action<int> Chosen;
    readonly TranslateTransform at=new TranslateTransform();
    readonly List<RadioButton> rows=new List<RadioButton>();
    internal Choices(string[] names,int chosen)
    {
        at.Y=chosen*Step;
        // A recess with the chosen one raised in it, like the choices of the app.
        Children.Add(new Glass(Face.Well,Look.Well,Look.Piece,null));
        Children.Add(new Glass(Face.Fill,Look.Accent,Look.Key,null) { Height=Step, Margin=new Thickness(4), VerticalAlignment=VerticalAlignment.Top, RenderTransform=at });
        var list=new StackPanel { Margin=new Thickness(4) };
        Children.Add(list);
        KeyboardNavigation.SetDirectionalNavigation(list,KeyboardNavigationMode.Cycle);
        KeyboardNavigation.SetTabNavigation(list,KeyboardNavigationMode.Once);
        for(int i=0;i<names.Length;i++)
        {
            int index=i;
            var words=Look.Text(17,i==chosen?Look.Ink:Look.Soft,true);
            // Each language in its own script, whatever the current one.
            words.FontFamily=Look.Font(i);
            words.Text=names[i];
            var ink=(SolidColorBrush)words.Foreground;
            var glow=Look.B(Color.FromArgb(0,255,255,255));
            var face=new Border { Height=Step, CornerRadius=new CornerRadius(Look.Key), Background=glow, Padding=new Thickness(16,0,16,0), Child=words };
            var row=new RadioButton { Template=Look.Bare("RadioButton"), FocusVisualStyle=Look.Focus, Cursor=Cursors.Hand, Content=face, IsChecked=i==chosen };
            AutomationProperties.SetName(row,names[i]);
            new Sink(row,face,.985);
            row.MouseEnter+=delegate { if(row.IsChecked!=true) Move.Tint(glow,Color.FromArgb(18,255,255,255),100); };
            row.MouseLeave+=delegate { Move.Tint(glow,Color.FromArgb(0,255,255,255)); };
            row.GotKeyboardFocus+=delegate { if(Keyboard.IsKeyDown(Key.Up)||Keyboard.IsKeyDown(Key.Down)) row.IsChecked=true; };
            row.Unchecked+=delegate { Move.Tint(ink,Look.Soft); };
            row.Checked+=delegate {
                Move.Tint(ink,Look.Ink);
                Move.Tint(glow,Color.FromArgb(0,255,255,255));
                Move.To(at,TranslateTransform.YProperty,index*Step,220,Curve.Out);
                if(Chosen!=null) Chosen(index);
            };
            rows.Add(row);
            list.Children.Add(row);
        }
    }
    internal void Choose(int i) { rows[i].IsChecked=true; }
}

// The scene of the app, flat: plates in a fan and, on the first one, the corners of
// the viewfinder and the ball. The plates stay still; they open while something is
// being done. The ball follows the mouse, shows the progress and ends as a tick.
class Mark : Canvas
{
    const double S=186, Half=.292*S, Bend=.155*S, Gap=.125*S, Lens=.125*S;
    const double Ring=.196*S, Thick=8, Round=2*Math.PI*(Ring-Thick/2)/Thick;
    const double CX=156, CY=104;
    const int N=8;
    readonly TranslateTransform[] corners=new TranslateTransform[4], away=new TranslateTransform[N];
    readonly ScaleTransform[] grown=new ScaleTransform[N];
    readonly Canvas[] arms=new Canvas[4];
    readonly SolidColorBrush arc=Look.B(Look.Accent), arcBack=Look.B(Color.FromArgb(70,0x21,0x07,0x03));
    readonly GradientStop shine=new GradientStop(Shade(Look.Accent,1),0), body=new GradientStop(Shade(Look.Accent,0),.45), dark=new GradientStop(Shade(Look.Accent,-1),1);
    readonly ScaleTransform size=new ScaleTransform(1,1);
    readonly TranslateTransform gaze=new TranslateTransform(), slip=new TranslateTransform();
    readonly Ellipse ring, back;
    readonly Canvas lens;
    readonly Path tick;
    Point want;
    bool looking, resting;
    static readonly int[] X={-1,1,1,-1}, Y={-1,-1,1,1};
    internal Mark()
    {
        Width=2*CX; Height=2*CY;
        RenderTransform=slip;
        // From the last to the first. All have the same shape, smaller and further.
        var shape=Sheet();
        for(int i=N-1;i>=0;i--)
        {
            away[i]=new TranslateTransform();
            grown[i]=new ScaleTransform(Math.Pow(.972,i),Math.Pow(.972,i));
            var both=new TransformGroup();
            both.Children.Add(grown[i]);
            both.Children.Add(away[i]);
            double t=i/(N-1.0);
            Color light=Mix(Look.C(0xff9a2e),Look.C(0xd9331a),t), deep=Mix(Look.C(0xff5a14),Look.C(0x7c160c),t);
            var plate=new Path { Data=shape, RenderTransform=both, StrokeThickness=1.4,
                Fill=new LinearGradientBrush(light,deep,new Point(.1,0),new Point(.75,1)) { Opacity=.95 },
                Stroke=new LinearGradientBrush(Color.FromArgb(210,0xff,0xc9,0x86),Color.FromArgb(70,0xff,0x9a,0x50),new Point(.2,0),new Point(.6,1)) };
            Add(plate,this);
        }
        Fan(1,0,Curve.Out);
        for(int i=0;i<4;i++)
        {
            string path=string.Format(System.Globalization.CultureInfo.InvariantCulture,"M{0},{1} L{2},{1} A{3},{3} 0 0 {6} {4},{5} L{4},{7}",
                X[i]*Gap,Y[i]*Half,X[i]*(Half-Bend),Bend,X[i]*Half,Y[i]*(Half-Bend),X[i]*Y[i]>0?0:1,Y[i]*Gap);
            corners[i]=new TranslateTransform();
            arms[i]=new Canvas { RenderTransform=corners[i] };
            Add(arms[i],this);
            // The shadow it leaves on the plate, then the piece with its lit side.
            Bar(path,Look.B(Color.FromArgb(76,0x5a,0x16,0x04)),5,arms[i]);
            Bar(path,Look.B(Look.C(0xcdb9a8)),1.2,arms[i]);
            Bar(path,Look.B(Look.White),0,arms[i]);
        }
        back=Circle(Ring,null,arcBack,this);
        ring=Circle(Ring,null,arc,this);
        ring.StrokeDashArray=new DoubleCollection(new[]{Round,Round});
        ring.StrokeDashOffset=Round;
        ring.StrokeDashCap=PenLineCap.Flat;
        ring.RenderTransformOrigin=new Point(.5,.5);
        ring.RenderTransform=new RotateTransform(-90);
        back.Opacity=ring.Opacity=0;
        var move=new TransformGroup();
        move.Children.Add(size);
        move.Children.Add(gaze);
        lens=new Canvas { RenderTransform=move };
        Add(lens,this);
        var under=Circle(Lens*1.12,new RadialGradientBrush(Color.FromArgb(120,0x5a,0x16,0x04),Color.FromArgb(0,0x5a,0x16,0x04)),null,lens);
        SetTop(under,GetTop(under)+7);
        var ball=new RadialGradientBrush { GradientOrigin=new Point(.36,.28), Center=new Point(.45,.42), RadiusX=.62, RadiusY=.62 };
        foreach(var stop in new[]{shine,body,dark}) ball.GradientStops.Add(stop);
        Circle(Lens,ball,null,lens);
        tick=new Path { Data=Geometry.Parse("M-15.4,.8 L-4.9,11.3 L16.2,-10.5"), Stroke=Look.B(Look.Ink), StrokeThickness=7.3, StrokeStartLineCap=PenLineCap.Round,
            StrokeEndLineCap=PenLineCap.Round, StrokeLineJoin=PenLineJoin.Round, StrokeDashArray=new DoubleCollection(new[]{6.6,6.6}), StrokeDashOffset=6.6, Opacity=0 };
        Add(tick,this);
    }
    static Color Mix(Color a,Color b,double t)
    {
        return Color.FromRgb((byte)(a.R+(b.R-a.R)*t),(byte)(a.G+(b.G-a.G)*t),(byte)(a.B+(b.B-a.B)*t));
    }
    static Color Shade(Color c,int side) { return side>0?Mix(c,Look.C(0xffffff),.45):side<0?Mix(c,Look.C(0x4a1206),.42):c; }
    void Add(UIElement e,Canvas into) { if(into==this) { SetLeft(e,CX); SetTop(e,CY); } into.Children.Add(e); }
    static void Bar(string path,Brush brush,double down,Canvas into)
    {
        var p=new Path { Data=Geometry.Parse(path), Stroke=brush, StrokeThickness=.078*S, StrokeStartLineCap=PenLineCap.Round, StrokeEndLineCap=PenLineCap.Round };
        SetTop(p,down);
        into.Children.Add(p);
    }
    Ellipse Circle(double r,Brush fill,Brush stroke,Canvas into)
    {
        var e=new Ellipse { Width=2*r, Height=2*r, Fill=fill, Stroke=stroke, StrokeThickness=stroke==null?0:Thick };
        double x=into==this?CX:0, y=into==this?CY:0;
        SetLeft(e,x-r); SetTop(e,y-r);
        into.Children.Add(e);
        return e;
    }
    /// The first plate as the app shows it: turned a little, so its sides lean.
    static Geometry Sheet()
    {
        Point[] at={new Point(-146,-84),new Point(112,-74),new Point(117,75),new Point(-139,93)};
        const double R=24;
        var g=new StreamGeometry();
        using(var c=g.Open()) for(int i=0;i<4;i++)
        {
            Point p=at[i];
            Vector a=at[(i+3)%4]-p, b=at[(i+1)%4]-p;
            a.Normalize(); b.Normalize();
            if(i==0) c.BeginFigure(p+a*R,true,true); else c.LineTo(p+a*R,true,true);
            c.BezierTo(p+a*R*.45,p+b*R*.45,p+b*R,true,true);
        }
        g.Freeze();
        return g;
    }
    /// How far apart the plates are: 1 at rest.
    void Fan(double open,int ms,Curve curve,int each=0)
    {
        for(int i=1;i<N;i++)
        {
            double x=open*30*(1-Math.Pow(.93,i))/.07, y=-x*.035;
            if(ms==0) { away[i].X=x; away[i].Y=y; continue; }
            Move.To(away[i],TranslateTransform.XProperty,x,ms,curve,i*each);
            Move.To(away[i],TranslateTransform.YProperty,y,ms,curve,i*each);
        }
    }
    void Grow(double to,int ms,Curve curve)
    {
        Move.To(grown[0],ScaleTransform.ScaleXProperty,to,ms,curve);
        Move.To(grown[0],ScaleTransform.ScaleYProperty,to,ms,curve);
    }
    void Open(double by,int ms,Curve curve)
    {
        for(int i=0;i<4;i++)
        {
            Move.To(corners[i],TranslateTransform.XProperty,X[i]*by,ms,curve);
            Move.To(corners[i],TranslateTransform.YProperty,Y[i]*by,ms,curve);
        }
    }
    void Swell(double to,int ms,Curve curve,int delay=0)
    {
        Move.To(size,ScaleTransform.ScaleXProperty,to,ms,curve,delay);
        Move.To(size,ScaleTransform.ScaleYProperty,to,ms,curve,delay);
    }
    /// First sight: the plates open, the frame closes on the ball, which comes up.
    internal void Enter()
    {
        if(!Move.Instant && !Move.Reduced) { Fan(.15,0,Curve.Out); Fan(1,620,Curve.Out,22); }
        for(int i=0;i<4;i++)
        {
            Move.From(arms[i],OpacityProperty,0,1,300,Curve.Out,60+i*45);
            Move.From(corners[i],TranslateTransform.XProperty,X[i]*24,0,620,Curve.Out,60+i*45);
            Move.From(corners[i],TranslateTransform.YProperty,Y[i]*24,0,620,Curve.Out,60+i*45);
        }
        Move.From(size,ScaleTransform.ScaleXProperty,.7,1,460,Curve.Back,340);
        Move.From(size,ScaleTransform.ScaleYProperty,.7,1,460,Curve.Back,340);
        Move.From(lens,OpacityProperty,0,1,200,Curve.Out,340);
    }
    /// Shutter: the frame closes and the plates gather for an instant at each step.
    internal void Snap()
    {
        if(Move.Instant || Move.Reduced) return;
        for(int i=0;i<4;i++) foreach(bool x in new[]{true,false}) Beat(corners[i],x,0,(x?X[i]:Y[i])*-6);
        for(int i=1;i<N;i++) foreach(bool x in new[]{true,false})
        {
            double rest=30*(1-Math.Pow(.93,i))/.07*(x?1:-.035);
            Beat(away[i],x,rest,rest*.55);
        }
    }
    static void Beat(TranslateTransform t,bool x,double rest,double to)
    {
        var a=new DoubleAnimationUsingKeyFrames();
        a.KeyFrames.Add(new EasingDoubleKeyFrame(to,KeyTime.FromTimeSpan(TimeSpan.FromMilliseconds(90)),new Bezier(Curve.Out)));
        a.KeyFrames.Add(new EasingDoubleKeyFrame(rest,KeyTime.FromTimeSpan(TimeSpan.FromMilliseconds(380)),new Bezier(Curve.Out)));
        t.BeginAnimation(x?TranslateTransform.XProperty:TranslateTransform.YProperty,a);
    }
    internal void Tone(Color c)
    {
        Move.Tint(shine,Shade(c,1),260);
        Move.Tint(body,c,260);
        Move.Tint(dark,Shade(c,-1),260);
    }
    internal void Refuse() { Move.Shake(slip); }
    /// The ball gives room to the ring of progress, and the first plate comes forward.
    internal void Work(Color c)
    {
        resting=true; want=new Point(); Wake();
        Move.Tint(arc,c,1);
        Tone(c);
        Open(7,320,Curve.Out);
        Grow(1.05,320,Curve.Out);
        Swell(.6,320,Curve.Out);
        Move.To(back,OpacityProperty,1,200,Curve.Out,80);
        Move.To(ring,OpacityProperty,1,200,Curve.Out,80);
        Move.From(ring,Shape.StrokeDashOffsetProperty,Round,Round,1,Curve.Out);
    }
    /// The fan opens with the bytes, never ahead of them.
    internal void Progress(double p,int ms)
    {
        Move.To(ring,Shape.StrokeDashOffsetProperty,Round*(1-p),ms,Curve.Out);
        Fan(1+.45*p,Math.Max(1,ms),Curve.Out);
    }
    /// It did not work: back to how it was.
    internal void Rest(Color c)
    {
        resting=false;
        Tone(c);
        Open(0,260,Curve.Out);
        Fan(1,260,Curve.Out);
        Grow(1,260,Curve.Out);
        Swell(1,260,Curve.Out);
        Move.To(back,OpacityProperty,0,140,Curve.Out);
        Move.To(ring,OpacityProperty,0,140,Curve.Out);
    }
    /// The one celebration: the ball fills the ring and becomes a tick.
    internal void Finish(Color c)
    {
        Tone(c);
        Move.To(back,OpacityProperty,0,200,Curve.Out,120);
        Move.To(ring,OpacityProperty,0,200,Curve.Out,120);
        Open(0,460,Curve.Back);
        Fan(1,520,Curve.Back,14);
        Grow(1,460,Curve.Out);
        Swell(Ring/Lens,460,Curve.Back);
        Move.To(tick,OpacityProperty,1,60,Curve.Out,220);
        Move.To(tick,Shape.StrokeDashOffsetProperty,0,340,Curve.Out,220);
    }
    /// The ball follows the mouse a little, with some inertia.
    internal void LookAt(Point p)
    {
        if(resting || Move.Reduced || Move.Instant) return;
        Vector v=p-new Point(CX,CY);
        double far=v.Length;
        want=far<1?new Point():(Point)(v/far*Math.Min(11,far/24));
        Wake();
    }
    internal void LookAhead() { if(!resting) { want=new Point(); Wake(); } }
    void Wake()
    {
        if(looking) return;
        looking=true;
        last=TimeSpan.Zero;
        CompositionTarget.Rendering+=Follow;
    }
    TimeSpan last;
    void Follow(object s,EventArgs e)
    {
        TimeSpan now=((RenderingEventArgs)e).RenderingTime;
        double dt=last==TimeSpan.Zero?.016:Math.Min(.05,(now-last).TotalSeconds);
        last=now;
        double k=1-Math.Exp(-dt*11);
        gaze.X+=(want.X-gaze.X)*k;
        gaze.Y+=(want.Y-gaze.Y)*k;
        if(Math.Abs(want.X-gaze.X)+Math.Abs(want.Y-gaze.Y)>.05) return;
        gaze.X=want.X; gaze.Y=want.Y;
        // Nothing left to do: no more frames.
        CompositionTarget.Rendering-=Follow;
        looking=false;
    }
}
