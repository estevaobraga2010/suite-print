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
    // Row is a part raised from Panel; Well is a recess in it.
    internal static readonly Color Panel=C(0x19191d), Row=C(0x222228), Well=C(0x0f0f12), Control=C(0x2a2a30), Hover=C(0x3b3b44),
        Line=C(0x2b2b31), White=C(0xffffff), Soft=C(0xd6d6dc), Muted=C(0x9c9ca6), Faint=C(0x5e5e68), Black=C(0),
        Accent=C(0x2b65ff), Red=C(0xff2d46), Green=C(0x00e676), Amber=C(0xffc21a);
    internal static Color C(int rgb) { return Color.FromRgb((byte)(rgb>>16),(byte)(rgb>>8),(byte)rgb); }
    internal static SolidColorBrush B(Color c) { return new SolidColorBrush(c); }
    internal static FontFamily Font(int language)
    {
        string more=language==3?"Microsoft YaHei UI":language==4?"Yu Gothic UI":"Segoe UI";
        return new FontFamily(new Uri("pack://application:,,,/"),"./fonts/#Montserrat, "+more);
    }
    const string Ns=" xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml' ";
    internal static object Xaml(string text)
    {
        int at=text.IndexOfAny(new[]{' ','>'});
        return XamlReader.Parse(text.Insert(at,Ns));
    }
    // Controls keep their keyboard and accessibility behaviour; only the looks are ours.
    internal static ControlTemplate Bare(string type) { return (ControlTemplate)Xaml("<ControlTemplate TargetType='"+type+"'><ContentPresenter/></ControlTemplate>"); }
    internal static readonly Style Focus=Ring(11), RowFocus=Ring(13);
    static Style Ring(int radius)
    {
        return (Style)Xaml("<Style><Setter Property='Control.Template'><Setter.Value><ControlTemplate><Rectangle Margin='-3' RadiusX='"+radius+"' RadiusY='"+radius
            +"' Stroke='#4A7DFF' StrokeThickness='2'/></ControlTemplate></Setter.Value></Setter></Style>");
    }
    internal static TextBlock Text(double size,Color color,bool bold)
    {
        return new TextBlock { FontSize=size, Foreground=B(color), FontWeight=bold?FontWeights.ExtraBold:FontWeights.SemiBold,
            TextWrapping=TextWrapping.Wrap, VerticalAlignment=VerticalAlignment.Center };
    }
}

// The glass of src/vidro.rs: sheets with a hairline on the bottom edge, raised
// controls, recesses, and buttons filled with one colour. Nothing shines outwards.
enum Face { Sheet, Raised, Well, Fill }
class Glass : Grid
{
    const double Sin=.5299, Cos=.8480; // 32 degrees
    static readonly double[][] At={ new[]{0,.32,.66,1}, new[]{0,.45,.45,1}, new[]{0,.5,.5,1}, new[]{0,.5,.5,1} };
    static readonly Color[][] Tones={
        new[]{Look.C(0x201e1d),Look.C(0x141316),Look.C(0x141418),Look.C(0x212229)},
        new[]{Look.C(0x26262b),Look.C(0x26262b),Look.C(0x26262b),Look.C(0x26262b)},
        new[]{Look.C(0x08080a),Look.C(0x08080a),Look.C(0x08080a),Look.C(0x08080a)} };
    readonly double radius;
    readonly LinearGradientBrush face=new LinearGradientBrush { MappingMode=BrushMappingMode.Absolute };
    readonly SolidColorBrush top=Look.B(White(0)), rim=Look.B(White(0)), over=Look.B(White(0));
    readonly double lip;
    internal Glass(Face kind,Color tone,double radius,UIElement child)
    {
        this.radius=radius;
        lip=kind==Face.Sheet?.345:kind==Face.Well?.1:0;
        for(int i=0;i<4;i++) face.GradientStops.Add(new GradientStop());
        Paint(kind,tone,0);
        if(child!=null) Children.Add(child);
    }
    static Color White(double alpha) { return Color.FromArgb((byte)(alpha*255+.5),255,255,255); }
    static Color[] Shades(Color c)
    {
        return new[]{c,c,c,c};
    }
    /// What it is made of, now; a control changes from one to another.
    internal void Paint(Face kind,Color tone,int ms)
    {
        Color[] to=kind==Face.Fill?Shades(tone):Tones[(int)kind];
        for(int i=0;i<4;i++)
        {
            var stop=face.GradientStops[i];
            stop.Offset=At[(int)kind][i];
            if(ms==0) stop.Color=to[i]; else Move.Tint(stop,to[i],ms);
        }
        double[] lit=kind==Face.Sheet?new[]{.07,.043}:kind==Face.Raised?new[]{.047,.043}:new[]{0.0,0};
        if(ms==0) { top.Color=White(lit[0]); rim.Color=White(lit[1]); }
        else { Move.Tint(top,White(lit[0]),ms); Move.Tint(rim,White(lit[1]),ms); }
    }
    /// A little more light while the mouse is over it.
    internal void Warm(bool on) { Move.Tint(over,White(on?.09:0),on?120:160); }
    protected override void OnRenderSizeChanged(SizeChangedInfo info)
    {
        base.OnRenderSizeChanged(info);
        double w=info.NewSize.Width, h=info.NewSize.Height, half=(w*Sin+h*Cos)/2;
        face.StartPoint=new Point(w/2-Sin*half,h/2+Cos*half);
        face.EndPoint=new Point(w/2+Sin*half,h/2-Cos*half);
    }
    protected override void OnRender(DrawingContext dc)
    {
        double w=ActualWidth, h=ActualHeight;
        if(w<2 || h<2) return;
        double r=Math.Min(radius,Math.Min(w,h)/2);
        dc.DrawRoundedRectangle(face,null,new Rect(0,0,w,h),r,r);
        dc.DrawRoundedRectangle(over,null,new Rect(0,0,w,h),r,r);
        dc.DrawRoundedRectangle(null,new Pen(rim,1),new Rect(.5,.5,w-1,h-1),r-.5,r-.5);
        var edge=new CombinedGeometry(GeometryCombineMode.Exclude,new RectangleGeometry(new Rect(0,0,w,h),r,r),new RectangleGeometry(new Rect(0,1,w,h),r,r));
        dc.DrawGeometry(top,null,edge);
        if(lip>0) dc.DrawRectangle(new LinearGradientBrush(new GradientStopCollection {
            new GradientStop(White(0),0), new GradientStop(White(lip),.5), new GradientStop(White(0),1) },0),null,new Rect(w*.08,h-1,w*.84,1));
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
    internal readonly TextBlock Words=Look.Text(15,Look.White,false);
    readonly SolidColorBrush ink;
    readonly Glass face;
    internal readonly TranslateTransform Slip=new TranslateTransform();
    internal Push(Color tone)
    {
        ink=(SolidColorBrush)Words.Foreground;
        Template=Look.Bare("Button");
        FocusVisualStyle=Look.RowFocus;
        Cursor=Cursors.Hand;
        Height=46;
        RenderTransform=Slip;
        Words.TextWrapping=TextWrapping.NoWrap;
        Words.HorizontalAlignment=HorizontalAlignment.Center;
        Words.Margin=new Thickness(22,0,22,0);
        face=new Glass(Made(tone),tone,10,Words);
        Content=face;
        new Sink(this,face,.97);
        MouseEnter+=delegate { face.Warm(true); };
        MouseLeave+=delegate { face.Warm(false); };
    }
    /// Grey buttons are raised glass; the others are filled with their colour.
    static Face Made(Color tone) { return tone==Look.Control?Face.Raised:Face.Fill; }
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
        SolidColorBrush fill=Look.B(Color.FromArgb(0,0x2a,0x2a,0x30)), ink=Look.B(Look.Soft);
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
        var face=new Border { Background=fill, CornerRadius=new CornerRadius(7), Height=38, Child=dock };
        Content=face;
        new Sink(this,face,.985);
        MouseEnter+=delegate { Move.Tint(fill,Look.Control,100); Move.Tint(ink,Look.White,100); };
        MouseLeave+=delegate { Move.Tint(fill,Color.FromArgb(0,0x2a,0x2a,0x30)); Move.Tint(ink,Look.Soft); };
    }
    static readonly Color C2=Look.C(0x4a7dff);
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
        SolidColorBrush fill=Look.B(Look.Black), ink=Look.B(Look.Muted);
        Content=new Border { Background=fill, CornerRadius=new CornerRadius(7), Child=new Path { Data=Geometry.Parse(shape), Stroke=ink, StrokeThickness=1.6,
            StrokeStartLineCap=PenLineCap.Round, StrokeEndLineCap=PenLineCap.Round, Width=12, Height=12,
            HorizontalAlignment=HorizontalAlignment.Center, VerticalAlignment=VerticalAlignment.Center } };
        MouseEnter+=delegate { Move.Tint(fill,danger?Look.Red:Look.Control,100); Move.Tint(ink,danger?Look.Black:Look.White,100); };
        MouseLeave+=delegate { Move.Tint(fill,Look.Black); Move.Tint(ink,Look.Muted); };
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
            var line=new Path { Data=Geometry.Parse("M5.5,12.5 L10,17 L18.5,7.5"), Stroke=Brushes.White, StrokeThickness=2.8,
                StrokeStartLineCap=PenLineCap.Round, StrokeEndLineCap=PenLineCap.Round, StrokeLineJoin=PenLineJoin.Round,
                StrokeDashArray=new DoubleCollection(new[]{7.0,7}), StrokeDashOffset=7, Opacity=0 };
            mark=pane=new Glass(Face.Fill,Look.Hover,7,line) { Width=24, Height=24, Margin=new Thickness(0,0,14,0) };
            DockPanel.SetDock(mark,Dock.Left);
            show=delegate(bool on) {
                Move.To(line,UIElement.OpacityProperty,on?1:0,on?60:120,Curve.Out);
                Move.To(line,Shape.StrokeDashOffsetProperty,on?0:7,on?240:120,Curve.Out);
            };
        }
        else
        {
            var at=new TranslateTransform();
            var knob=new Border { Width=22, Height=22, CornerRadius=new CornerRadius(9), Background=Brushes.White, HorizontalAlignment=HorizontalAlignment.Left, Margin=new Thickness(3,0,0,0), RenderTransform=at };
            mark=pane=new Glass(Face.Fill,Look.Hover,11,knob) { Width=50, Height=28, Margin=new Thickness(14,0,0,0) };
            DockPanel.SetDock(mark,Dock.Right);
            show=delegate(bool on) { Move.To(at,TranslateTransform.XProperty,on?22:0,200,Curve.Out); };
        }
        mark.VerticalAlignment=VerticalAlignment.Center;
        dock.Children.Add(mark);
        dock.Children.Add(Words);
        dock.Margin=new Thickness(16,0,16,0);
        var face=new Glass(Face.Raised,Look.Row,10,dock) { MinHeight=54 };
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

// One of a few choices; the blue bar slides to the chosen one.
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
        Children.Add(new Glass(Face.Well,Look.Well,12,null));
        Children.Add(new Glass(Face.Fill,Look.Accent,8,null) { Height=Step, Margin=new Thickness(4), VerticalAlignment=VerticalAlignment.Top, RenderTransform=at });
        var list=new StackPanel { Margin=new Thickness(4) };
        Children.Add(list);
        KeyboardNavigation.SetDirectionalNavigation(list,KeyboardNavigationMode.Cycle);
        KeyboardNavigation.SetTabNavigation(list,KeyboardNavigationMode.Once);
        for(int i=0;i<names.Length;i++)
        {
            int index=i;
            var words=Look.Text(15,i==chosen?Look.White:Look.Soft,false);
            // Each language in its own script, whatever the current one.
            words.FontFamily=Look.Font(i);
            words.Text=names[i];
            var ink=(SolidColorBrush)words.Foreground;
            var glow=Look.B(Color.FromArgb(0,255,255,255));
            var face=new Border { Height=Step, CornerRadius=new CornerRadius(8), Background=glow, Padding=new Thickness(16,0,16,0), Child=words };
            var row=new RadioButton { Template=Look.Bare("RadioButton"), FocusVisualStyle=Look.Focus, Cursor=Cursors.Hand, Content=face, IsChecked=i==chosen };
            AutomationProperties.SetName(row,names[i]);
            new Sink(row,face,.985);
            row.MouseEnter+=delegate { if(row.IsChecked!=true) Move.Tint(glow,Color.FromArgb(18,255,255,255),100); };
            row.MouseLeave+=delegate { Move.Tint(glow,Color.FromArgb(0,255,255,255)); };
            row.GotKeyboardFocus+=delegate { if(Keyboard.IsKeyDown(Key.Up)||Keyboard.IsKeyDown(Key.Down)) row.IsChecked=true; };
            row.Unchecked+=delegate { Move.Tint(ink,Look.Soft); };
            row.Checked+=delegate {
                Move.Tint(ink,Look.White);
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

// The capture mark of the icon (tools/icon.mjs), alive: it focuses, looks at the
// mouse, shows the progress and ends as a tick.
class Mark : Canvas
{
    const double S=230, Half=.292*S, Bend=.1*S, Gap=.125*S, Lens=.132*S;
    const double Ring=.196*S, Thick=9, Round=2*Math.PI*(Ring-Thick/2)/Thick;
    readonly TranslateTransform[] corners=new TranslateTransform[4];
    readonly Path[] arms=new Path[4];
    readonly SolidColorBrush light=Look.B(Look.Accent), arc=Look.B(Look.Accent), arcBack=Look.B(Look.Control);
    readonly ScaleTransform size=new ScaleTransform(1,1);
    readonly TranslateTransform gaze=new TranslateTransform(), slip=new TranslateTransform();
    readonly Ellipse ring, back;
    readonly Path tick;
    Point want;
    bool looking, resting;
    static readonly int[] X={-1,1,1,-1}, Y={-1,-1,1,1};
    internal Mark()
    {
        Width=Height=S;
        RenderTransform=slip;
        for(int i=0;i<4;i++)
        {
            string shape=string.Format(System.Globalization.CultureInfo.InvariantCulture,"M{0},{1} L{2},{1} A{3},{3} 0 0 {6} {4},{5} L{4},{7}",
                X[i]*Gap,Y[i]*Half,X[i]*(Half-Bend),Bend,X[i]*Half,Y[i]*(Half-Bend),X[i]*Y[i]>0?0:1,Y[i]*Gap);
            corners[i]=new TranslateTransform();
            arms[i]=new Path { Data=Geometry.Parse(shape), Stroke=Brushes.White, StrokeThickness=.092*S, StrokeStartLineCap=PenLineCap.Round,
                StrokeEndLineCap=PenLineCap.Round, RenderTransform=corners[i] };
            SetLeft(arms[i],S/2); SetTop(arms[i],S/2);
            Children.Add(arms[i]);
        }
        back=Circle(Ring,null,arcBack);
        ring=Circle(Ring,null,arc);
        ring.StrokeDashArray=new DoubleCollection(new[]{Round,Round});
        ring.StrokeDashOffset=Round;
        ring.StrokeDashCap=PenLineCap.Flat;
        ring.RenderTransformOrigin=new Point(.5,.5);
        ring.RenderTransform=new RotateTransform(-90);
        back.Opacity=ring.Opacity=0;
        var lens=Circle(Lens,light,null);
        lens.RenderTransformOrigin=new Point(.5,.5);
        var both=new TransformGroup();
        both.Children.Add(size);
        both.Children.Add(gaze);
        lens.RenderTransform=both;
        tick=new Path { Data=Geometry.Parse("M-19,1 L-6,14 L20,-13"), Stroke=Brushes.Black, StrokeThickness=9, StrokeStartLineCap=PenLineCap.Round,
            StrokeEndLineCap=PenLineCap.Round, StrokeLineJoin=PenLineJoin.Round, StrokeDashArray=new DoubleCollection(new[]{6.6,6.6}), StrokeDashOffset=6.6, Opacity=0 };
        SetLeft(tick,S/2); SetTop(tick,S/2);
        Children.Add(tick);
    }
    Ellipse Circle(double r,Brush fill,Brush stroke)
    {
        var e=new Ellipse { Width=2*r, Height=2*r, Fill=fill, Stroke=stroke, StrokeThickness=stroke==null?0:Thick };
        SetLeft(e,S/2-r); SetTop(e,S/2-r);
        Children.Add(e);
        return e;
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
    /// First sight: the frame closes on the lens, which lights up.
    internal void Enter()
    {
        for(int i=0;i<4;i++)
        {
            Move.From(arms[i],OpacityProperty,0,1,300,Curve.Out,60+i*45);
            Move.From(corners[i],TranslateTransform.XProperty,X[i]*30,0,620,Curve.Out,60+i*45);
            Move.From(corners[i],TranslateTransform.YProperty,Y[i]*30,0,620,Curve.Out,60+i*45);
        }
        Move.From(size,ScaleTransform.ScaleXProperty,.7,1,460,Curve.Back,340);
        Move.From(size,ScaleTransform.ScaleYProperty,.7,1,460,Curve.Back,340);
        var lens=(UIElement)Children[6];
        Move.From(lens,OpacityProperty,0,1,200,Curve.Out,340);
    }
    /// Shutter: the frame closes for an instant at each step.
    internal void Snap()
    {
        if(Move.Instant || Move.Reduced) return;
        for(int i=0;i<4;i++) foreach(bool x in new[]{true,false})
        {
            var a=new DoubleAnimationUsingKeyFrames();
            a.KeyFrames.Add(new EasingDoubleKeyFrame((x?X[i]:Y[i])*-7,KeyTime.FromTimeSpan(TimeSpan.FromMilliseconds(90)),new Bezier(Curve.Out)));
            a.KeyFrames.Add(new EasingDoubleKeyFrame(0,KeyTime.FromTimeSpan(TimeSpan.FromMilliseconds(330)),new Bezier(Curve.Out)));
            corners[i].BeginAnimation(x?TranslateTransform.XProperty:TranslateTransform.YProperty,a);
        }
    }
    internal void Tone(Color c) { Move.Tint(light,c,260); }
    internal void Refuse() { Move.Shake(slip); }
    /// The lens gives room to the ring of progress.
    internal void Work(Color c)
    {
        resting=true; want=new Point(); Wake();
        Move.Tint(arc,c,1);
        Tone(c);
        Open(9,320,Curve.Out);
        Swell(.62,320,Curve.Out);
        Move.To(back,OpacityProperty,1,200,Curve.Out,80);
        Move.To(ring,OpacityProperty,1,200,Curve.Out,80);
        Move.From(ring,Shape.StrokeDashOffsetProperty,Round,Round,1,Curve.Out);
    }
    internal void Progress(double p,int ms) { Move.To(ring,Shape.StrokeDashOffsetProperty,Round*(1-p),ms,Curve.Out); }
    /// It did not work: back to how it was.
    internal void Rest(Color c)
    {
        resting=false;
        Tone(c);
        Open(0,260,Curve.Out);
        Swell(1,260,Curve.Out);
        Move.To(back,OpacityProperty,0,140,Curve.Out);
        Move.To(ring,OpacityProperty,0,140,Curve.Out);
    }
    /// The one celebration: the lens fills the ring and becomes a tick.
    internal void Finish(Color c)
    {
        Tone(c);
        Move.Tint(arc,c,260);
        Move.Tint(arcBack,c,260);
        Open(0,460,Curve.Back);
        Swell(Ring/Lens,460,Curve.Back);
        Move.To(tick,OpacityProperty,1,60,Curve.Out,220);
        Move.To(tick,Shape.StrokeDashOffsetProperty,0,340,Curve.Out,220);
    }
    /// The lens follows the mouse a little, with some inertia.
    internal void LookAt(Point p)
    {
        if(resting || Move.Reduced || Move.Instant) return;
        Vector v=p-new Point(S/2,S/2);
        double far=v.Length;
        want=far<1?new Point():(Point)(v/far*Math.Min(9,far/28));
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
