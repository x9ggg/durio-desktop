import sys, io
import uharfbuzz as hb
from fontTools.ttLib import TTFont
t=TTFont(sys.argv[1]); t.flavor=None; b=io.BytesIO(); t.save(b)
face=hb.Face(b.getvalue()); font=hb.Font(face)
for feats in ({}, {"liga":False}, {"liga":False,"calt":False}):
  for s in ["a -- b","b --port","s--a","dev -- --port","x -> y","it's--a.txt"]:
    buf=hb.Buffer(); buf.add_str(s); buf.guess_segment_properties()
    hb.shape(font,buf,feats)
    out=[(font.glyph_to_string(i.codepoint),p.x_advance,p.x_offset) for i,p in zip(buf.glyph_infos,buf.glyph_positions)]
    print(feats, repr(s), out)
