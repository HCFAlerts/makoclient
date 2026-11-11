package eu.makoclient.oracle;

import java.io.File;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import org.lwjgl.BufferUtils;
import org.lwjgl.opengl.GL11;
import org.lwjgl.opengl.GL30;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.option.KeyBinding;
import net.minecraft.client.util.ScreenshotUtils;
import org.lwjgl.opengl.Display;

public final class Shot {
	private static final String DIR = System.getProperty("mako.shot.dir");
	private static final long START_MS = Long.getLong("mako.shot.start", 3000L);
	private static final long EVERY_MS = Long.getLong("mako.shot.every", 100L);
	private static final int COUNT = Integer.getInteger("mako.shot.count", 1);
	private static final boolean TAB = Boolean.getBoolean("mako.shot.tab");

	private static final String PROBE_OUT = System.getProperty("mako.probe.out");
	private static final int PROBE_X0 = Integer.getInteger("mako.probe.x0", 0);
	private static final int PROBE_X1 = Integer.getInteger("mako.probe.x1", 1);
	private static final int PROBE_Y = Integer.getInteger("mako.probe.y", 0);
	private static final long PROBE_UNTIL_MS = Long.getLong("mako.probe.ms", 12000L);
	private static final StringBuilder PROBE_LOG = new StringBuilder();
	private static boolean probeWritten;

	private static long joinedAt;
	private static int taken;

	private Shot() {
	}

	private static int fboId(MinecraftClient mc) {
		Object fb = mc.getFramebuffer();
		for (java.lang.reflect.Field f : fb.getClass().getDeclaredFields()) {
			if (f.getType() == int.class && (f.getName().equals("field_7986") || f.getName().equals("fbo") || f.getName().equals("f"))) {
				try {
					f.setAccessible(true);
					return f.getInt(fb);
				} catch (IllegalAccessException e) {
					throw new IllegalStateException(e);
				}
			}
		}
		throw new IllegalStateException("no fbo field");
	}

	private static void probe(MinecraftClient mc, long now) {
		if (PROBE_OUT == null || probeWritten) {
			return;
		}
		if (now - joinedAt > PROBE_UNTIL_MS) {
			probeWritten = true;
			try {
				Files.write(new File(PROBE_OUT).toPath(), PROBE_LOG.toString().getBytes(StandardCharsets.UTF_8));
			} catch (IOException e) {
				throw new IllegalStateException(e);
			}
			System.exit(0);
		}
		int width = PROBE_X1 - PROBE_X0;
		ByteBuffer buffer = BufferUtils.createByteBuffer(width * 3);
		GL30.glBindFramebuffer(GL30.GL_READ_FRAMEBUFFER, fboId(mc));
		GL11.glReadPixels(PROBE_X0, Display.getHeight() - 1 - PROBE_Y, width, 1, GL11.GL_RGB, GL11.GL_UNSIGNED_BYTE, buffer);
		GL30.glBindFramebuffer(GL30.GL_READ_FRAMEBUFFER, 0);
		PROBE_LOG.append(now);
		for (int i = 0; i < width * 3; i++) {
			PROBE_LOG.append(' ').append(buffer.get(i) & 0xff);
		}
		PROBE_LOG.append('\n');
	}

	public static void beforeFrame(MinecraftClient mc) {
		if ((DIR == null && PROBE_OUT == null) || mc.world == null || mc.player == null || (DIR != null && PROBE_OUT == null && taken >= COUNT)) {
			return;
		}
		long now = System.currentTimeMillis();
		if (joinedAt == 0) {
			joinedAt = now;
		}
		probe(mc, now);
		if (TAB) {
			KeyBinding.setKeyPressed(mc.options.playerListKey.getCode(), true);
		}
		if (DIR == null || taken >= COUNT || now - joinedAt < START_MS + taken * EVERY_MS) {
			return;
		}
		ScreenshotUtils.saveScreenshot(new File(DIR), "shot-" + now + ".png", Display.getWidth(), Display.getHeight(), mc.getFramebuffer());
		taken++;
		if (taken >= COUNT && PROBE_OUT == null) {
			System.exit(0);
		}
	}
}
