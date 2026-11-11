package eu.makoclient.oracle;

import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.List;
import net.minecraft.client.MinecraftClient;
import org.lwjgl.opengl.GL11;

public final class Bench {
	private static final String INFO = System.getProperty("mako.bench.info");
	private static final String OUT = System.getProperty("mako.bench.out");
	private static final long WARMUP_NANOS = Long.getLong("mako.bench.warmup", 20L) * 1_000_000_000L;
	private static final long MEASURE_NANOS = Long.getLong("mako.bench.seconds", 30L) * 1_000_000_000L;

	private static boolean infoWritten;
	private static long joinedAt;
	private static long startedAt;
	private static long lastFrame;
	private static double cpuStart;
	private static boolean finished;
	private static final List<Float> TIMES_MS = new ArrayList<>();

	private Bench() {
	}

	public static void beforeTick(MinecraftClient mc) {
		if (INFO == null || mc.world == null || mc.player == null) {
			return;
		}
		mc.options.hudHidden = true;
		if (infoWritten) {
			return;
		}
		infoWritten = true;
		String text = "gl_renderer=" + GL11.glGetString(GL11.GL_RENDERER) + "\n"
			+ "gl_vendor=" + GL11.glGetString(GL11.GL_VENDOR) + "\n"
			+ "gl_version=" + GL11.glGetString(GL11.GL_VERSION) + "\n"
			+ "java=" + System.getProperty("java.version") + " " + System.getProperty("java.vm.name") + "\n";
		write(INFO, text);
	}

	public static void beforeFrame(MinecraftClient mc) {
		if (OUT == null || finished || mc.world == null || mc.player == null) {
			return;
		}
		long now = System.nanoTime();
		if (joinedAt == 0) {
			joinedAt = now;
			return;
		}
		if (startedAt == 0) {
			if (now - joinedAt >= WARMUP_NANOS) {
				startedAt = now;
				lastFrame = now;
				cpuStart = cpuSeconds();
			}
			return;
		}
		TIMES_MS.add((now - lastFrame) / 1e6f);
		lastFrame = now;
		if (now - startedAt < MEASURE_NANOS) {
			return;
		}
		finished = true;
		StringBuilder text = new StringBuilder();
		text.append(String.format("# wall_s=%.3f cpu_s=%.3f rss_kb=%d%n", (now - startedAt) / 1e9, cpuSeconds() - cpuStart, peakRssKb()));
		for (Float t : TIMES_MS) {
			text.append(String.format("%.4f%n", t));
		}
		write(OUT, text.toString());
	}

	private static double cpuSeconds() {
		try {
			String stat = new String(Files.readAllBytes(new File("/proc/self/stat").toPath()), StandardCharsets.UTF_8);
			String[] fields = stat.substring(stat.lastIndexOf(')') + 2).split(" ");
			return (Double.parseDouble(fields[11]) + Double.parseDouble(fields[12])) / 100.0;
		} catch (IOException | RuntimeException e) {
			return 0.0;
		}
	}

	private static long peakRssKb() {
		try {
			for (String line : Files.readAllLines(new File("/proc/self/status").toPath(), StandardCharsets.UTF_8)) {
				if (line.startsWith("VmHWM:")) {
					return Long.parseLong(line.substring(6).trim().split(" ")[0]);
				}
			}
		} catch (IOException | RuntimeException e) {
			return 0;
		}
		return 0;
	}

	private static void write(String path, String text) {
		try {
			File file = new File(path);
			file.getParentFile().mkdirs();
			Files.write(file.toPath(), text.getBytes(StandardCharsets.UTF_8));
		} catch (IOException e) {
			throw new IllegalStateException(e);
		}
	}
}
