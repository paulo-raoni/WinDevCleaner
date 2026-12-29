import sys
from fontTools.ttLib import TTFont
from fontTools import subset

# Latin, Latin-1, Latin Extended-A/B, general punctuation, currency, arrows, a few math signs.
TEXT = "U+0020-007E,U+00A0-024F,U+2009-2027,U+202F-203A,U+20AC,U+2122,U+2190-2193,U+2212,U+2248,U+2260,U+2264,U+2265,U+2713,U+2717"
ICONS = ("plug unplug clock package trash-2 list-checks hard-drive info undo-2 triangle-alert arrow-down chevron-left "
         "check x pause play scan-face sun moon languages user circle-alert "
         "chart-pie trending-up circle-question-mark layout-grid app-window "
         "chevron-right chevron-down code globe puzzle cpu history refresh-cw lock memory-stick bug settings "
         "message-square-text grip-vertical panel-right picture-in-picture-2 copy")

def cut(font, unicodes, out, features):
    options = subset.Options()
    options.layout_features = features
    options.name_IDs = ["*"]
    options.hinting = False
    options.desubroutinize = True
    options.recalc_timestamp = False
    s = subset.Subsetter(options)
    s.populate(unicodes=unicodes)
    s.subset(font)
    font.flavor = None
    font.recalcTimestamp = False
    font.save(out)

kind, src, out = sys.argv[1:4]
font = TTFont(src, recalcTimestamp=False)
if kind == "inter":
    # egui applies no OpenType feature: the digits are mapped to their fixed-width forms.
    for table in font["cmap"].tables:
        for name, code in zip("zero one two three four five six seven eight nine".split(), range(0x30, 0x3A)):
            if code in table.cmap:
                table.cmap[code] = name + ".tf"
    cut(font, subset.parse_unicodes(TEXT), out, ["kern", "mark", "mkmk", "ccmp", "locl", "calt"])
elif kind == "mono":
    cut(font, subset.parse_unicodes(TEXT + ",U+2500-257F"), out, ["ccmp", "locl", "mark", "mkmk"])
else:
    import json
    codes = json.load(open(sys.argv[4]))
    wanted = [codes[n] for n in ICONS.split()]
    for n in ICONS.split():
        print(f"{n} U+{codes[n]:04X}")
    # Its ligature table (icon names typed as text) is not used, and does not decompile.
    del font["GSUB"]
    cut(font, wanted, out, [])
