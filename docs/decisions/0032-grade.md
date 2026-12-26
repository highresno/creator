# 32. Grade: light and colour of a picture in one effect

Accepted, 2026-12-26. Magnus asked for a grading effect as good as the Camera Raw filter, and pointed to the one in his app Imagine. He
tried a prototype and said "Den ser veldig riktig ut, implimenter den".

## What it is for him

One effect with a histogram and seven sections: Light, Colour, Curve, Colour Mixer, Colour Grading, Effects and Vignette. A section
folds, is switched off, and goes back as a whole. He pulls at the histogram, at the wheels, or at a colour in the picture. All values
have keys, drivers and code, and the effect has Mix, blend mode and mask as any other.

## How

- **Sections** are data in the schema (`ParamSpec::in_section`, `schema::grade::SECTIONS`), and are shown by what shows the sections he
  makes in a graph himself. An effect with many values gets them with one word for each value.
- **A wheel is a pair of numbers**, across and up, and its control is `Control::Wheel`. As an angle, a colour that goes from
  350 to 10 degrees over time would run through all the others. As a place it takes the short way.
- **The mathematics** of the tones, the mixer and the wheels is that of Imagine, which is his own app. Only that: he said yes to it on a
  card. How it looks is made here, of our own parts.
- **Highlights, Shadows, Whites, Blacks and Dehaze never measure the picture.** In Camera Raw they do. In a film that would make the light
  pump when something bright goes past. Here the limits are fixed, in stops from middle grey, and the haze has a colour he picks.
- **Soft highlights** of a log film is moved behind the effects when there is a Grade that is on. It bends the brightest light, and Grade
  must have that light to bring it back. Films without Grade look as before, and there is a test for it.
- **What the histogram counts** and the colours he picks come from the picture itself, tapped where the effect is while it is drawn
  (`Look::tapped`). Nothing is drawn twice. Only effects whose histogram is on screen are tapped.
- What is all black or all white can be marked in the viewer. It is never in an export.
- It is no node: the histogram, the wheels and the tools need more room than a node has.

## Tested

19 settings on three photos, one of them S-Log3, beside the prototype: 0.03 to 0.24 of 255 apart in the middle, at most 8.3 in one pixel.
In the window: every way to pull at something, sections, pipettes, three layers, the small wheel in the timeline.

## Limits

- Speed in 4K, and how it looks on his own Sony films, need his PC.
- Not in it: a colour of his own picked beside the eight, and a panel with vectorscope and waveform. Left out on purpose: Auto and
  noise reduction. Grain, sharpening and Denoise are effects of their own.
