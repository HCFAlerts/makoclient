package eu.makoclient.oracle;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import net.minecraft.client.MinecraftClient;

public final class CinematicProbe {
	private static final String INPUT = System.getProperty("mako.cinematic.input");
	private static final String OUTPUT = System.getProperty("mako.cinematic.output");
	private static final String WORLD = "mako-cinematic-oracle";
	public static boolean sampling;
	public static int mouseX;
	public static int mouseY;

	private static boolean started;
	private static boolean complete;

	private CinematicProbe() {}

	public static void beforeFrame(MinecraftClient mc) {
		if (INPUT == null || complete) {
			return;
		}
		if (!started) {
			if (mc.currentScreen == null) {
				return;
			}
			started = true;
			mc.startIntegratedServer(WORLD, WORLD, new net.minecraft.world.level.LevelInfo(
					47L, net.minecraft.world.level.LevelInfo.GameMode.CREATIVE, false, false,
					net.minecraft.world.level.LevelGeneratorType.FLAT));
			return;
		}
		if (mc.player == null || mc.world == null) {
			return;
		}
		complete = true;
		boolean focused = mc.focused;
		boolean skipGameRender = mc.skipGameRender;
		boolean smooth = mc.options.smoothCameraEnabled;
		boolean invert = mc.options.invertYMouse;
		float sensitivity = mc.options.sensitivity;
		try {
			mc.focused = true;
			mc.skipGameRender = true;
			sampling = true;
			StringBuilder out = new StringBuilder();
			for (String line : Files.readAllLines(Paths.get(INPUT), StandardCharsets.UTF_8)) {
				if (line.isEmpty() || line.startsWith("#")) {
					continue;
				}
				String[] fields = line.split(" ");
				switch (fields[0]) {
					case "start":
						mc.player.yaw = Float.parseFloat(fields[1]);
						mc.player.pitch = Float.parseFloat(fields[2]);
						mc.options.smoothCameraEnabled = false;
						mc.gameRenderer.tick();
						mouseX = mouseY = 0;
						mc.gameRenderer.render(0.0F, 0L);
						break;
					case "settings":
						mc.options.sensitivity = Float.parseFloat(fields[1]);
						mc.options.invertYMouse = Boolean.parseBoolean(fields[2]);
						break;
					case "toggle":
						mc.options.smoothCameraEnabled = !mc.options.smoothCameraEnabled;
						break;
					case "tick":
						mc.gameRenderer.tick();
						break;
					case "frame":
						mouseX = Integer.parseInt(fields[2]);
						mouseY = -Integer.parseInt(fields[3]);
						mc.gameRenderer.render(Float.parseFloat(fields[1]), 0L);
						out.append(String.format("%08x %08x%n",
								Float.floatToRawIntBits(mc.player.yaw),
								Float.floatToRawIntBits(mc.player.pitch)));
						break;
					default:
						throw new IllegalArgumentException(line);
				}
			}
			Files.write(Paths.get(OUTPUT), out.toString().getBytes(StandardCharsets.UTF_8));
		} catch (IOException e) {
			throw new IllegalStateException("Could not record the cinematic camera", e);
		} finally {
			sampling = false;
			mc.focused = focused;
			mc.skipGameRender = skipGameRender;
			mc.options.smoothCameraEnabled = smooth;
			mc.options.invertYMouse = invert;
			mc.options.sensitivity = sensitivity;
			mc.scheduleStop();
		}
	}
}
