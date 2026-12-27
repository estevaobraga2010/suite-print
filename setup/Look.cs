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
    internal static readonly Color Panel=C(0x131316), Tile=C(0x1d1d22), Control=C(0x2a2a30), Hover=C(0x3b3b44),
        Line=C(0x26262b), White=C(0xffffff), Soft=C(0xd6d6dc), Muted=C(0x9c9ca6), Faint=C(0x5e5e68), Black=C(0),
        Accent=C(0x2b65ff), AccentHover=C(0x4a7dff), Red=C(0xff2d46), RedHover=C(0xff5a6e), Green=C(0x00e676), Amber=C(0xffc21a);
    internal static Color C(int rgb) { return Color.FromRgb((byte)(rgb>>16),(byte)(rgb>>8),(byte)rgb); }
    internal static SolidColorBrush B(Color c) { return new SolidColorBrush(c); }
    internal static FontFamily Font(int language)
    {
        string more=language==3?"Microsoft YaHei UI":language==4?"Yu Gothic UI":"Segoe UI";
        return new FontFamily(new Uri("pack://application:,,,/"),"./fonts/#Inter, "+more);
    }
    const string Ns=" xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml' ";
    internal static object Xaml(string text)
    {
        int at=text.IndexOfAny(new[]{' ','>'});
        return XamlReader.Parse(text.Insert(at,Ns));
    }
    // Controls keep their keyboard and accessibility behaviour; only the looks are ours.
    internal static ControlTemplate Bare(string type) { return (ControlTemplate)Xaml("<ControlTemplate TargetType='"+type+"'><ContentPresenter/></ControlTemplate>"); }
    internal static readonly Style Focus=(Style)Xaml("<Style><Setter Property='Control.Template'><Setter.Value><ControlTemplate>"
        +"<Rectangle Margin='-3' RadiusX='13' RadiusY='13' Stroke='#4A7DFF' StrokeThickness='2'/></ControlTemplate></Setter.Value></Setter></Style>");
    internal static TextBlock Text(double size,Color color,bool bold)
    {
        return new TextBlock { FontSize=size, Foreground=B(color), FontWeight=bold?FontWeights.ExtraBold:FontWeights.SemiBold,
            TextWrapping=TextWrapping.Wrap, VerticalAlignment=VerticalAlignment.Center };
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
    readonly SolidColorBrush fill, ink;
    Color rest, over;
    internal readonly TranslateTransform Slip=new TranslateTransform();
    internal Push(Color rest,Color over)
    {
        this.rest=rest; this.over=over;
        fill=Look.B(rest);
        ink=(SolidColorBrush)Words.Foreground;
        Template=Look.Bare("Button");
        FocusVisualStyle=Look.Focus;
        Cursor=Cursors.Hand;
        Height=44;
        RenderTransform=Slip;
        Words.TextWrapping=TextWrapping.NoWrap;
        Words.HorizontalAlignment=HorizontalAlignment.Center;
        var face=new Border { CornerRadius=new CornerRadius(10), Background=fill, Padding=new Thickness(22,0,22,0), Child=Words };
        Content=face;
        new Sink(this,face,.97);
        MouseEnter+=delegate { Move.Tint(fill,this.over,120); };
        MouseLeave+=delegate { Move.Tint(fill,this.rest); };
    }
    internal void Paint(Color rest,Color over,Color text)
    {
        this.rest=rest; this.over=over;
        Move.Tint(fill,IsMouseOver?over:rest,220);
        Move.Tint(ink,text,220);
    }
    internal void Say(string text) { AutomationProperties.SetName(this,text); Move.Words(Words,text); }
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
        Content=new Border { Background=fill, Child=new Path { Data=Geometry.Parse(shape), Stroke=ink, StrokeThickness=1.6,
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
        FocusVisualStyle=Look.Focus;
        Cursor=Cursors.Hand;
        RenderTransform=Slip;
        SolidColorBrush row=Look.B(Look.Tile), track=Look.B(Look.Hover);
        var dock=new DockPanel();
        FrameworkElement mark;
        Action<bool> show;
        if(tick)
        {
            var line=new Path { Data=Geometry.Parse("M5.5,12.5 L10,17 L18.5,7.5"), Stroke=Brushes.White, StrokeThickness=2.8,
                StrokeStartLineCap=PenLineCap.Round, StrokeEndLineCap=PenLineCap.Round, StrokeLineJoin=PenLineJoin.Round,
                StrokeDashArray=new DoubleCollection(new[]{7.0,7}), StrokeDashOffset=7, Opacity=0 };
            mark=new Border { Width=24, Height=24, CornerRadius=new CornerRadius(7), Background=track, Child=line, Margin=new Thickness(0,0,14,0) };
            DockPanel.SetDock(mark,Dock.Left);
            show=delegate(bool on) {
                Move.To(line,UIElement.OpacityProperty,on?1:0,on?60:120,Curve.Out);
                Move.To(line,Shape.StrokeDashOffsetProperty,on?0:7,on?240:120,Curve.Out);
            };
        }
        else
        {
            var at=new TranslateTransform();
            var knob=new Ellipse { Width=22, Height=22, Fill=Brushes.White, HorizontalAlignment=HorizontalAlignment.Left, Margin=new Thickness(3,0,0,0), RenderTransform=at };
            mark=new Border { Width=50, Height=28, CornerRadius=new CornerRadius(14), Background=track, Child=knob, Margin=new Thickness(14,0,0,0) };
            DockPanel.SetDock(mark,Dock.Right);
            show=delegate(bool on) { Move.To(at,TranslateTransform.XProperty,on?22:0,200,Curve.Out); };
        }
        mark.VerticalAlignment=VerticalAlignment.Center;
        dock.Children.Add(mark);
        dock.Children.Add(Words);
        var face=new Border { CornerRadius=new CornerRadius(12), Background=row, Padding=new Thickness(16,0,16,0), MinHeight=54, Child=dock };
        Content=face;
        new Sink(this,face,.985);
        RoutedEventHandler change=delegate {
            bool on=IsChecked==true;
            Move.Tint(track,on?Look.Accent:Look.Hover);
            show(on);
        };
        Checked+=change;
        Unchecked+=change;
        MouseEnter+=delegate { Move.Tint(row,Look.Control,120); };
        MouseLeave+=delegate { Move.Tint(row,Look.Tile); };
    }
    internal void Say(string text) { AutomationProperties.SetName(this,text); Move.Words(Words,text); }
}

// One of a few choices; the blue bar slides to the chosen one.
class Choices : Grid
{
    const double Row=52;
    internal event Action<int> Chosen;
    readonly TranslateTransform at=new TranslateTransform();
    readonly List<RadioButton> rows=new List<RadioButton>();
    internal Choices(string[] names,int chosen)
    {
        at.Y=chosen*Row;
        Children.Add(new Border { Height=Row, CornerRadius=new CornerRadius(10), Background=Look.B(Look.Accent), VerticalAlignment=VerticalAlignment.Top, RenderTransform=at });
        var list=new StackPanel();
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
            var face=new Border { Height=Row, CornerRadius=new CornerRadius(10), Background=glow, Padding=new Thickness(16,0,16,0), Child=words };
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
                Move.To(at,TranslateTransform.YProperty,index*Row,220,Curve.Out);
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
