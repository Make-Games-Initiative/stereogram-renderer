# Third-party notices

stereogram-renderer is MIT licensed (see `LICENSE`). Some shader snippets are adapted from the sources below.

## Hash without Sine (David Hoskins)

Used as `hash` / `hash21` in `src/shaders/calm_depth.wgsl`, `src/shaders/datamosh.wgsl`, `src/shaders/stereogram.wgsl` and `src/shaders/viewport_3d.wgsl`. Source: https://www.shadertoy.com/view/4djSRW

```
MIT License

Copyright (c) 2014 David Hoskins.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Inigo Quilez

`sd_box`, `sd_torus`, `op_smooth_union` (polynomial smooth-min) and `hash2` in `src/shaders/calm_depth.wgsl` follow formulas from Inigo Quilez's articles (https://iquilezles.org/articles/distfunctions/, https://iquilezles.org/articles/smin/), published under the MIT License.

## Interleaved gradient noise (Jorge Jimenez)

The blue-noise pattern in `src/shaders/calm_depth.wgsl` uses the interleaved gradient noise formula from Jorge Jimenez, "Next Generation Post Processing in Call of Duty: Advanced Warfare" (SIGGRAPH 2014).
