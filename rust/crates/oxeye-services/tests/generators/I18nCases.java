import java.util.*; import java.io.*; import java.nio.charset.StandardCharsets;
public class I18nCases {
 static class C extends ResourceBundle.Control {
  @Override public ResourceBundle newBundle(String baseName, Locale locale, String format, ClassLoader loader, boolean reload) throws IOException {
   String bn = toBundleName(baseName, locale); String rn = toResourceName(bn, "properties");
   InputStream s = loader.getResourceAsStream(rn);
   if (s==null) return null;
   return new PropertyResourceBundle(new InputStreamReader(s, StandardCharsets.UTF_8)); } }
 static String q(String s){ StringBuilder b=new StringBuilder("\""); for(char c: s.toCharArray()){ switch(c){case '"':b.append("\\\"");break;case '\\':b.append("\\\\");break;case '\n':b.append("\\n");break;case '\r':b.append("\\r");break;case '\t':b.append("\\t");break; default: if(c<0x20||c>0x7e) b.append(String.format("\\u%04x",(int)c)); else b.append(c);} } return b.append('"').toString(); }
 public static void main(String[] a) throws Exception {
  StringBuilder o = new StringBuilder("{\n\"properties\":[\n");
  String[] props = {
   "a=b\nc = d\n e:f\ng h\ni\n", "# comment\n! another\nk=v\n   # not comment? yes comment\nk2=v2", "long=one \\\n   two \\\n three\nnext=1",
   "uni=\\u00B0C\\u0041\nesc=a\\tb\\nc\\\\d\\=e\\qz", "bad=\\u12G4", "bad2=\\u12", "key\\ with\\ space=v\nk\\=eq=1\nk\\:c:2",
   "crlf=1\r\ncr=2\rlf=3\n", "cont=a\\\n\nafter=1", "cont2=a\\\n#notcomment\nafter=1", "dup=1\ndup=2", "empty=\nnovalue\n=nokey\n", "sep== x\nsep2 = : y\nsep3:=z",
   "trail=abc   \ntrail2=abc\\\n", "end=\\\\", "end2=abc\\", "surr=\\uD83D\\uDE00 x", "tab\tkey\tval", "ff\fkey\fval", "\\#hash=1\n#x\\\ny=2", "k=v\\\r\n  cont\r\nz=1", "  lead=1\n\t\ttab=2", "a=b#c\nd=e!f", "x=\\u0000y", "nl=\n\n\n", "=", ":", "a\\\nb=c", "k = v \\\n  w"
  };
  boolean first=true;
  for (String p: props) {
   if(!first) o.append(",\n"); first=false;
   o.append("{\"input\":").append(q(p)).append(",\"expected\":");
   try { Properties pr = new Properties(); pr.load(new StringReader(p)); TreeMap<String,String> m = new TreeMap<>(); for(String k: pr.stringPropertyNames()) m.put(k, pr.getProperty(k));
     o.append("["); boolean f2=true; for(Map.Entry<String,String> e: m.entrySet()){ if(!f2)o.append(","); f2=false; o.append("[").append(q(e.getKey())).append(",").append(q(e.getValue())).append("]"); } o.append("]");
   } catch (IllegalArgumentException e) { o.append("null"); }
   o.append("}");
  }
  o.append("\n],\n\"formats\":[\n");
  List<Object[]> fm = new ArrayList<>();
  String[] ft = {"%d","%5d","%-5d|","%05d","%+d","% d","%,d","%(d","%s","%S","%10s","%-10s|","%.2s","%.0f","%.1f","%.2f","%.3f","%8.2f","%-8.1f|","%08.2f","%+.1f","%,.2f","%f","%.0f%%","%1$s %1$s","%2$s %1$s","%s %<s","%n","%%","%5%","%x","%e","%.f","%","abc%","%d%d","%s %s", "%.10f", "%.15f", "%.20f"};
  Object[][] argsets = { {1}, {-42}, {1234567}, {0}, {"txt"}, {"ab"}, {0.5}, {1.5}, {2.5}, {0.15}, {-0.15}, {99.95}, {1e-5}, {123456789.987654321}, {1e20}, {0.0}, {-0.0}, {Double.NaN}, {Double.POSITIVE_INFINITY}, {1.0/3}, {2.675}, {1, 2}, {"a","b"}, {0.000123}, {12.5, 3}, {} };
  for (String t: ft) for (Object[] as: argsets) {
    String r; try { r = "\"ok\",\"value\":"+q(String.format(Locale.US, t, as)); } catch (Exception e) { r = "\"err\",\"value\":"+q(e.getClass().getSimpleName()); }
    StringBuilder ab = new StringBuilder("["); for(int i=0;i<as.length;i++){ if(i>0)ab.append(","); Object x=as[i]; if(x instanceof Integer) ab.append("[\"i\",").append(x).append("]"); else if(x instanceof Double){ double d=(Double)x; ab.append("[\"f\",").append(q(Double.toString(d))).append("]"); } else ab.append("[\"s\",").append(q((String)x)).append("]"); } ab.append("]");
    if(fm.size()>0) o.append(",\n");
    o.append("{\"template\":").append(q(t)).append(",\"args\":").append(ab).append(",\"status\":").append(r).append("}");
    fm.add(null);
  }
  o.append("\n],\n\"double_to_string\":[");
  double[] ds = {0.0,-0.0,1.0,1e-3,9.99e-4,1e7,9999999.0,1.5e-10,123456789.0,0.1,1.0/3,1e21,-2.5e-5,Double.MIN_VALUE,Double.MAX_VALUE,100.0,12345.678};
  for(int i=0;i<ds.length;i++){ if(i>0)o.append(","); o.append("[").append(q(Double.toString(ds[i]))).append("]"); }
  o.append("],\n\"bundles\":{\n");
  String[][] locs = {{"en","US"},{"es","ES"},{"it","IT"},{"ja","JP"},{"ja","Ryukyuan"},{"ko","KR"},{"pl","PL"},{"pt","PT"},{"pt","BR"},{"ru","RU"},{"zh","CN"},{"zh","TW"},{"fr","FR"},{"uk","UA"},{"cs","CZ"},{"tr","TR"}};
  for (int li=0; li<locs.length; li++) {
   Locale l = new Locale(locs[li][0], locs[li][1]);
   ResourceBundle b = ResourceBundle.getBundle("lang/I18n", l, new C());
   o.append(q(locs[li][0]+"_"+locs[li][1])).append(":{");
   TreeSet<String> keys = new TreeSet<>(b.keySet()); boolean f3=true;
   for (String k: keys) { if(!f3)o.append(","); f3=false; o.append(q(k)).append(":").append(q(b.getString(k))); }
   o.append("}"); if(li<locs.length-1)o.append(",\n");
  }
  o.append("\n}}\n");
  try (Writer w = new OutputStreamWriter(new FileOutputStream(a[0]), StandardCharsets.UTF_8)) { w.write(o.toString()); }
 }}
