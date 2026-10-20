using System.Reflection;
using System.Text.Json;
using System.Runtime.Loader;
AssemblyLoadContext.Default.Resolving += (_, name) => {
    var path = Path.GetFullPath(Path.Combine("reference/assemblies", name.Name + ".dll"));
    return File.Exists(path) ? AssemblyLoadContext.Default.LoadFromAssemblyPath(path) : null;
};
var sizes = new[] { ViewModel.PenSize.VerySmall, ViewModel.PenSize.Small, ViewModel.PenSize.Medium, ViewModel.PenSize.Large, ViewModel.PenSize.VeryLarge };
var fading = new[] {ViewModel.FadingInkMode.Off, ViewModel.FadingInkMode.Short, ViewModel.FadingInkMode.Medium, ViewModel.FadingInkMode.Long, ViewModel.FadingInkMode.VeryLong};
var arrow = typeof(InkWindow.ShapesSurface).GetMethods(BindingFlags.NonPublic | BindingFlags.Static).Single(m=>m.Name.StartsWith("calculateArrowLineEnds"));
Console.WriteLine(JsonSerializer.Serialize(new {
    pen_widths=sizes.Select(s=>EpicPen.Core.penSizeToFloat.Invoke(s)).ToArray(),
    widths=sizes.Select(s=>EpicPen.Core.penSizeToFloat2.Invoke(s)).ToArray(),
    fades=fading.Select(f=> { var t=InkWindow.Utils.fadingInkModeToTimeSpans(f); return t==null ? null : new[] {t.Value.Item1.TotalSeconds,t.Value.Item2.TotalSeconds};}).ToArray(),
    arrows=sizes.Select(s=> { var result=(Tuple<CrossPlatformUI.Point,CrossPlatformUI.Point>)arrow.Invoke(null,new object[]{new CrossPlatformUI.Point(0,0),new CrossPlatformUI.Point(300,0),s})!; return new[]{new[]{result.Item1.X,result.Item1.Y},new[]{result.Item2.X,result.Item2.Y}};}).ToArray()
}, new JsonSerializerOptions{WriteIndented=true}));
