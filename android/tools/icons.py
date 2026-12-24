"""Writes res/drawable/ic_<name>.xml from the desktop app's icon table (its src/icon.rs, given as the argument),
so both apps draw the same icons. Run when that table changes."""
import re, sys
s = open(sys.argv[1], encoding="utf-8").read()
def rect(m):
    x, y, w, h, r = (float(m.group(k)) for k in ("x", "y", "w", "h", "r"))
    return (f"M{x+r},{y} H{x+w-r} A{r},{r} 0 0 1 {x+w},{y+r} V{y+h-r} A{r},{r} 0 0 1 {x+w-r},{y+h} "
            f"H{x+r} A{r},{r} 0 0 1 {x},{y+h-r} V{y+r} A{r},{r} 0 0 1 {x+r},{y} Z")
def circle(m):
    x, y, r = (float(m.group(k)) for k in ("x", "y", "r"))
    return f"M{x-r},{y} A{r},{r} 0 1 0 {x+r},{y} A{r},{r} 0 1 0 {x-r},{y} Z"
for name, svg in re.findall(r'\("(\w+)", "(<svg.*?</svg>)"\)', s):
    width = re.search(r"stroke-width='([\d.]+)'", svg).group(1)
    paths = []
    for tag in re.findall(r"<(?:path|rect|circle)[^>]*/>", svg):
        if tag.startswith("<path"):
            paths.append(re.search(r"d='([^']*)'", tag).group(1))
        elif tag.startswith("<rect"):
            paths.append(rect(re.search(r"x='(?P<x>[\d.]+)' y='(?P<y>[\d.]+)' width='(?P<w>[\d.]+)' height='(?P<h>[\d.]+)' rx='(?P<r>[\d.]+)'", tag)))
        else:
            paths.append(circle(re.search(r"cx='(?P<x>[\d.]+)' cy='(?P<y>[\d.]+)' r='(?P<r>[\d.]+)'", tag)))
    body = "\n".join(
        f'    <path android:pathData="{d}" android:strokeColor="#ffffff" android:strokeWidth="{width}"\n'
        f'        android:strokeLineCap="round" android:strokeLineJoin="round" android:fillColor="#00000000" />' for d in paths)
    open(f"res/drawable/ic_{name}.xml", "w", encoding="utf-8", newline="\n").write(
        '<?xml version="1.0" encoding="utf-8"?>\n<vector xmlns:android="http://schemas.android.com/apk/res/android" '
        'android:width="24dp" android:height="24dp"\n    android:viewportWidth="24" android:viewportHeight="24">\n' + body + "\n</vector>\n")
    print(name, end=" ")
