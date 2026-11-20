# Cinematic camera parity

- Record raw player yaw and pitch after scripted mouse frames in Java 1.8.9. Include ticks without frames, frames without motion, sensitivity changes, invert mouse and off/on transitions.
- Apply the queued keybind change on the simulation tick. Accumulate render-frame mouse samples and update two filters per tick. Apply each filter's output through the existing player rotation path using the elapsed partial tick.
- Replay the Java trace in the differential suite and test the configured keybind through the client. Preserve the immediate input route when the toggle is off.

## Record and replay

From `tools/oracle-189` in PowerShell with JDK 21 and a desktop session:

```powershell
$trace = (Resolve-Path '../../crates/mako-difftest/traces/1.8.9-camera').Path
.\gradlew.bat --no-daemon runClient "-PcinematicInput=$trace/mouse.txt" "-PcinematicOutput=$trace/java.txt"
```

The probe runs the 1.8.9 client renderer with scripted hardware mouse counts and partial ticks. It records yaw and pitch as raw float bits after every frame. From the repository root, run `cargo test -p mako-difftest --test cinematic_camera_189` to compare the recording with Rust.
