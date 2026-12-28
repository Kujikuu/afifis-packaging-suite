# Makes Geist-Digits.ttf: digits that are all equally wide, so numbers under each other line up.
import sys
from fontTools.ttLib import TTFont
from fontTools import subset
f=TTFont(sys.argv[1]); 
names={}
for r in f['GSUB'].table.FeatureList.FeatureRecord:
    if r.FeatureTag=='tnum':
        for i in r.Feature.LookupListIndex:
            for s in f['GSUB'].table.LookupList.Lookup[i].SubTable: names.update(s.mapping)
for t in f['cmap'].tables:
    for k,v in list(t.cmap.items()):
        if v in names: t.cmap[k]=names[v]
o=subset.Options(); o.layout_features=[]; o.name_IDs=['*']; o.notdef_outline=True
s=subset.Subsetter(o); s.populate(unicodes=[ord(c) for c in '0123456789.,-+']); s.subset(f)
f.save(sys.argv[2]); c=f.getBestCmap(); print([f['hmtx'][c[ord(d)]][0] for d in '0123456789'])
