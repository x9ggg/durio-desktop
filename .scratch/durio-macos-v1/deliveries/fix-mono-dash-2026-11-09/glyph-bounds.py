import sys
from fontTools.ttLib import TTFont
f=TTFont(sys.argv[1]); gs=f.getGlyphSet()
from fontTools.pens.boundsPen import BoundsPen
for n in ["hyphen","hyphen_hyphen.liga","space"]:
    p=BoundsPen(gs); gs[n].draw(p); print(n, "advance",f['hmtx'][n][0],"bounds",p.bounds)
