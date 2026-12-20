import java.awt.Color; import java.util.*; import java.io.*;
public class ThemeCases {
 static Color interp(float t, Color c0, Color c1){
  float[] hsv0 = Color.RGBtoHSB(c0.getRed(), c0.getGreen(), c0.getBlue(), null);
  float[] hsv1 = Color.RGBtoHSB(c1.getRed(), c1.getGreen(), c1.getBlue(), null);
  float h;
  if (Math.abs(hsv1[0] - hsv0[0]) < 0.5f) { h = hsv1[0] * t + hsv0[0] * (1.0f - t); }
  else { if (hsv1[0] < hsv0[0]) hsv1[0]++; else hsv0[0]++; h = hsv1[0] * t + hsv0[0] * (1.0f - t); if (h > 1) h--; }
  float s = hsv1[1] * t + hsv0[1] * (1.0f - t); float v = hsv1[2] * t + hsv0[2] * (1.0f - t);
  return Color.getHSBColor(h, s, v); }
 static Color get(Color[] colors, double t){ int n = colors.length - 1; t *= n; int i0 = (int) Math.floor(t); int i1 = (int) Math.ceil(t);
  i0 = Math.max(Math.min(i0, n), 0); i1 = Math.max(Math.min(i1, n), 0); return interp((float) (t - Math.floor(t)), colors[i0], colors[i1]); }
 static String q(String s){ return "\""+s.replace("\\","\\\\").replace("\"","\\\"")+"\""; }
 public static void main(String[] a) throws Exception {
  Random r = new Random(7); StringBuilder o = new StringBuilder("{\"color_maps\":[\n");
  List<Color[]> maps = new ArrayList<>();
  maps.add(new Color[]{Color.RED, Color.YELLOW, new Color(0x00CE29)});
  maps.add(new Color[]{new Color(0xFF0000), new Color(0x9C9C00), new Color(0x00CE29)});
  for (int i=0;i<40;i++) maps.add(new Color[]{new Color(r.nextInt(1<<24)), new Color(r.nextInt(1<<24)), new Color(r.nextInt(1<<24))});
  maps.add(new Color[]{new Color(0x808080), new Color(0), new Color(0xFFFFFF)});
  maps.add(new Color[]{new Color(0xFF0001), new Color(0xFF0100), new Color(0x01FF00)});
  maps.add(new Color[]{new Color(0x123456)});
  for (int m=0;m<maps.size();m++){ Color[] cs = maps.get(m); if(m>0)o.append(",\n"); o.append("{\"colors\":[");
   for(int i=0;i<cs.length;i++){ if(i>0)o.append(","); o.append(cs[i].getRGB()&0xFFFFFF);} o.append("],\"samples\":[");
   double[] ts = new double[40]; for(int i=0;i<37;i++) ts[i]=i/36.0*1.2-0.1; ts[37]=0.5; ts[38]=1.0; ts[39]=Double.NaN;
   for(int i=0;i<ts.length;i++){ if(i>0)o.append(","); Color c = get(cs, ts[i]); o.append("[").append(q(Double.toString(ts[i]))).append(",").append(c.getRGB()&0xFFFFFF).append("]"); }
   o.append("]}"); }
  o.append("\n],\"split\":[\n");
  String[] ss = {"","a","a.b","a..b",".a","a.",".","..","a.b.","...a...","\u00e9.b"};
  for(int i=0;i<ss.length;i++){ if(i>0)o.append(",\n"); String[] p = ss[i].split("\\."); o.append("{\"input\":").append(q(ss[i])).append(",\"parts\":["); for(int j=0;j<p.length;j++){ if(j>0)o.append(","); o.append(q(p[j])); } o.append("]}"); }
  o.append("\n],\"interpolate\":[");
  Color base = new Color(10,200,255), other = new Color(255,0,100); float[] tf = {0f,0.1f,0.25f,0.5f,0.75f,0.999f,1f};
  for(int i=0;i<tf.length;i++){ if(i>0)o.append(","); float t=tf[i]; int rr=(int)(base.getRed()*(1f-t)+other.getRed()*t), gg=(int)(base.getGreen()*(1f-t)+other.getGreen()*t), bb=(int)(base.getBlue()*(1f-t)+other.getBlue()*t); o.append("[").append(q(Float.toString(t))).append(",").append(new Color(rr,gg,bb).getRGB()&0xFFFFFF).append("]"); }
  o.append("]}\n");
  try (Writer w = new FileWriter(a[0])) { w.write(o.toString()); }
 }}
