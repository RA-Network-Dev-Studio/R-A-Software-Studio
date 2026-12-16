$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies @('System.Drawing.Common','System.Drawing.Primitives','System.ComponentModel.Primitives','System.ComponentModel.TypeConverter','System.Drawing','System.Private.Windows.Core','System.Private.Windows.GdiPlus') -TypeDefinition @'
using System;
using System.IO;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
public static class StudioMark {
 static byte[] Mark(int n,Image master) {
 using(var bmp=new Bitmap(n,n))
 using(var g=Graphics.FromImage(bmp))
 using(var output=new MemoryStream()){
 g.InterpolationMode=InterpolationMode.HighQualityBicubic;
 g.PixelOffsetMode=PixelOffsetMode.HighQuality;
 using(var attr=new ImageAttributes()){
 attr.SetWrapMode(WrapMode.TileFlipXY);
 g.DrawImage(master,new Rectangle(0,0,n,n),0,0,master.Width,master.Height,GraphicsUnit.Pixel,attr);
 }
 bmp.Save(output,ImageFormat.Png);return output.ToArray();
 }}
 public static void Build(string dir,bool light){
 string name=Path.Combine(dir,light?"velocity-light":"velocity-dark");
 using(var master=Image.FromFile(Path.Combine(dir,"branding","ra-"+Path.GetFileName(name)+".png"))){
 File.WriteAllBytes(name+".png",Mark(160,master));
 int[] sizes={16,18,20,24,28,32,40,48,56,64,72,80,96,128,256};
 using(var f=new BinaryWriter(File.Create(name+".ico"))){
 f.Write((short)0);f.Write((short)1);f.Write((short)sizes.Length);
 int offset=6+16*sizes.Length;byte[][] data=new byte[sizes.Length][];
 for(int i=0;i<sizes.Length;i++){int n=sizes[i];data[i]=Mark(n,master);f.Write((byte)n);f.Write((byte)n);f.Write((short)0);f.Write((short)1);f.Write((short)32);f.Write(data[i].Length);f.Write(offset);offset+=data[i].Length;}
 foreach(var bytes in data)f.Write(bytes);
 }}}
}
'@
foreach($light in $false,$true){[StudioMark]::Build((Resolve-Path "$PSScriptRoot/../assets").Path,$light)}
