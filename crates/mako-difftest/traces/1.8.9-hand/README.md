# First-person rendering, Java Edition 1.8.9

The samples are from the installed 1.8.9 client with its default resource pack, a fixed camera on a local flat-world fixture, and normal FOV. The probe read the OpenGL model-view and projection matrices at the baked item draw and the empty right-arm draw. The fixture supplied the inputs below and the game rendered the poses.

Each line contains the case name, 16 column-major model-view values and three projection coefficients (`m00`, `m11`, `m32`) that affect screen position. The other projection coefficients map depth, which has a different range in WebGPU.

| Case | Input |
| --- | --- |
| sword, pickaxe, stone, apple, bow, potion, empty | Fully equipped, still |
| swing | Diamond sword at swing progress 0.35 |
| equip | Diamond sword at equip progress 0.75 |
| block, block-hit | Diamond sword in use, with swing progress 0 or 0.35 |
| draw | Bow in use, 14 ticks elapsed, tick delta 0 |
| eat, drink | Apple or potion in use, 11 ticks left, tick delta 0 |
| bob | Diamond sword with walk distance 0.31 and maximum current and previous stride set to 0.08 |
| sway | Diamond sword with the rendered arm pitch and yaw lagging the actual view by 10 and -20 degrees |
