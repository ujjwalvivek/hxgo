# hxgo media

hxgo shares helide's mark (from helide-rs media/) and has its own wordmark, HXGO, drawn the way helide's welcome screen draws HELIDE. hxgo is helide-web's counterpart for the phone, so its main colours are helide-web's paper theme. rose is the second set, the dark colours hxgo started with.

Everything here is made by build.py, which also copies the icons, wordmarks and iPhone launch screens into web/public. Rebuild with:

```
python3 media/build.py
```

It needs rsvg-convert and ImageMagick. The outputs are committed.

| File | What it is |
|---|---|
| svg/hxgo.svg | The icon with a frame: favicons and small sizes |
| svg/hxgo-mark.svg | The mark full-bleed with no frame, for the iPhone home screen, which rounds the corners itself |
| svg/hxgo-maskable.svg | The mark inside Android's safe zone |
| svg/hxgo-wordmark.svg | The wordmark for light backgrounds |
| svg/hxgo-wordmark-dark.svg | The paper wordmark for dark backgrounds |
| svg/hxgo-rose*.svg | The same set in rose |
| png/ | PNGs of the above, 16 to 1024 |
| hxgo.ico, hxgo-rose.ico | Favicons, 16, 32 and 48 |

Colours:

| Set | Background | Ink | Lines |
|---|---|---|---|
| paper | #f8f1e3 | #9a3b26 | #9c9183 |
| rose | #2A0E1A | #D392A7 | #72314A |
