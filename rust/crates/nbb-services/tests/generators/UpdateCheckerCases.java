import java.util.*; import java.util.regex.*; import java.io.*; import java.time.Instant;
public class UpdateCheckerCases {
 static int[] getSemanticVersion(String s) {
  try { Pattern p = Pattern.compile("\\d+\\.\\d+\\.\\d+"); Matcher m = p.matcher(s);
   if (m.find()) { String[] split = m.group().split("\\."); int[] version = new int[split.length]; for (int i = 0; i < split.length; i++) version[i] = Integer.parseInt(split[i]); return version; }
  } catch (Exception e) { } return null; }
 static int compareVersions(int[] a, int[] b) {
  if (a == b) return 0; if (b == null) return 1; if (a == null) return -1;
  int m = Math.max(a.length, b.length);
  for (int i = 0; i < m; i++) { int v_a = i < a.length ? a[i] : 0; int v_b = i < b.length ? b[i] : 0; if (v_a > v_b) return 1; if (v_b > v_a) return -1; } return 0; }
 static String q(String s){ StringBuilder b=new StringBuilder("\""); for(char c: s.toCharArray()){ if(c=='"'||c=='\\') b.append('\\').append(c); else if(c<0x20||c>0x7e) b.append(String.format("\\u%04x",(int)c)); else b.append(c);} return b.append('"').toString(); }
 public static void main(String[] a) throws Exception {
  String[] vs = {"1.5.2","v1.5.2","Ninjabrain Bot 1.5.3","1.5","2","1.2.3.4","01.02.003","99999999999.1.1","a1.2b1.2.3","\u0663.\u0664.\u0665","1.2.3-beta","11.2.3","x1.2.3.4.5y","","...","1..2.3","1.10.0","1.9.9","v2.0.0-rc1","12345678901234567890.1.1","2147483647.0.0","2147483648.0.0"};
  StringBuilder o = new StringBuilder("{\"versions\":[");
  for (int i=0;i<vs.length;i++){ if(i>0)o.append(","); int[] v = getSemanticVersion(vs[i]); o.append("[").append(q(vs[i])).append(",").append(v==null?"null":Arrays.toString(v)).append("]"); }
  o.append("],\"compare\":[");
  boolean f=true;
  for (String x: vs) for (String y: vs) { if(!f)o.append(","); f=false; o.append("[").append(q(x)).append(",").append(q(y)).append(",").append(compareVersions(getSemanticVersion(x), getSemanticVersion(y))).append("]"); }
  o.append("],\"instants\":[");
  String[] is = {"2007-12-03T10:15:30.00Z","2024-01-31T23:59:59Z","2024-01-31T23:59:59.123456789Z","2024-02-29T00:00:00Z","2024-01-31T23:59:59+01:00","2024-01-31T23:59:59.5-05:30","2024-01-31T23:59:59","2024-01-31 23:59:59Z","2024-13-01T00:00:00Z","2023-02-29T00:00:00Z","1969-12-31T23:59:59Z","2024-01-31T23:59Z","2024-01-31T24:00:00Z","2016-12-31T23:59:60Z","abc",""};
  for (int i=0;i<is.length;i++){ if(i>0)o.append(","); String r; try { Instant t = Instant.parse(is[i]); r = "["+t.getEpochSecond()+","+t.getNano()+"]"; } catch(Exception e){ r="null"; } o.append("[").append(q(is[i])).append(",").append(r).append("]"); }
  o.append("]}\n");
  try (Writer w = new FileWriter(a[0])) { w.write(o.toString()); }
 }}
