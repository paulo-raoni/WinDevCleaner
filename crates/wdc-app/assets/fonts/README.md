# Embedded fonts

Each file is a subset made by `subset.py` in this folder. The licence of each is next to it.

| File | Source | Licence |
|---|---|---|
| `Inter-latin.ttf` | Inter 4.1, `variable/InterVariable.woff2` of the npm package `inter-ui` 4.1.1; variable `wght` and `opsz`, digits mapped to their fixed-width forms | `Inter-OFL.txt` |
| `JetBrainsMono-latin.ttf` | JetBrains Mono 2.304 Regular, Debian package `fonts-jetbrains-mono` 2.304+ds-4 | `JetBrainsMono-OFL.txt` |
| `Lucide-subset.ttf` | Lucide 1.96.0, `font/lucide.ttf` of the npm package `lucide-static` | `Lucide-LICENSE.txt` |

## How they were made

Python 3.13 with fontTools 4.60.1 and brotli 1.1.0, from an empty folder, with `DIR` standing for this
folder:

```sh
python3 -m venv venv
venv/bin/pip install fonttools==4.60.1 brotli==1.1.0
npm pack inter-ui@4.1.1 lucide-static@1.96.0
mkdir inter lucide
tar xzf inter-ui-4.1.1.tgz -C inter
tar xzf lucide-static-1.96.0.tgz -C lucide
venv/bin/python DIR/subset.py inter inter/package/variable/InterVariable.woff2 DIR/Inter-latin.ttf
venv/bin/python DIR/subset.py mono /usr/share/fonts/truetype/jetbrains-mono/JetBrainsMono-Regular.ttf DIR/JetBrainsMono-latin.ttf
venv/bin/python DIR/subset.py icons lucide/package/font/lucide.ttf DIR/Lucide-subset.ttf lucide/package/font/codepoints.json
```

The last command prints the code point of each icon, as `src/ui/kit/icons.rs` writes them. A new icon
is added to `ICONS` in `subset.py` and to that file.

egui's default fonts stay behind these as fallback, because a path may hold any alphabet.
