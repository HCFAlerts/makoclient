package eu.makoclient.oracle;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import java.io.File;
import java.io.IOException;
import java.lang.reflect.Field;
import java.lang.reflect.Modifier;
import net.minecraft.item.Item;
import net.minecraft.item.ItemStack;
import java.nio.FloatBuffer;
import java.nio.charset.StandardCharsets;
import org.lwjgl.BufferUtils;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.option.KeyBinding;
import net.minecraft.client.util.ScreenshotUtils;
import org.lwjgl.opengl.Display;
import org.lwjgl.opengl.GL11;
import org.lwjgl.opengl.GL30;

public final class HandProbe {
	private static final String OUT = System.getProperty("mako.hand.out");
	private static final boolean FAST = Boolean.getBoolean("mako.hand.fast");
	private static final boolean SLIM_ONLY = Boolean.getBoolean("mako.hand.slim");
	private static final Gson GSON = new GsonBuilder().setPrettyPrinting().create();

	private static boolean started;
	private static boolean done;
	private static int waitFrames;
	private static String activePose;
	private static final Map<String, List<Map<String, Object>>> GL_MATRICES = new LinkedHashMap<>();
	private static final FloatBuffer MV_BUF = BufferUtils.createFloatBuffer(16);
	private static final FloatBuffer PROJ_BUF = BufferUtils.createFloatBuffer(16);

	public static void recordGl(String kind) {
		if (activePose == null) {
			return;
		}
		MV_BUF.clear();
		PROJ_BUF.clear();
		GL11.glGetFloat(GL11.GL_MODELVIEW_MATRIX, MV_BUF);
		GL11.glGetFloat(GL11.GL_PROJECTION_MATRIX, PROJ_BUF);
		float[] mv = new float[16];
		float[] proj = new float[16];
		MV_BUF.get(mv);
		PROJ_BUF.get(proj);
		Map<String, Object> entry = new LinkedHashMap<>();
		entry.put("kind", kind);
		entry.put("mv", mv);
		entry.put("proj", proj);
		GL_MATRICES.computeIfAbsent(activePose, k -> new ArrayList<>()).add(entry);
	}

	private HandProbe() {
	}

	public static void beforeFrame(MinecraftClient mc) {
		if (OUT == null || done || mc.world == null || mc.player == null) {
			return;
		}
		mc.options.pauseOnLostFocus = false;
		mc.options.guiScale = 3;
		mc.options.fov = 70.0F;
		mc.options.bobView = true;
		if (mc.currentScreen != null) {
			mc.setScreen(null);
		}
		mc.focused = true;
		waitFrames++;
		if (waitFrames < 40) {
			return;
		}
		if (started) {
			return;
		}
		started = true;
		try {
			runAll(mc);
		} catch (Throwable t) {
			t.printStackTrace();
			System.exit(1);
		} finally {
			done = true;
			System.exit(0);
		}
	}

	private static void runAll(MinecraftClient mc) throws IOException {
		File outDir = new File(OUT);
		outDir.mkdirs();

		mc.setScreen(null);
		mc.focused = true;
		mc.options.pauseOnLostFocus = false;
		mc.options.guiScale = 3;
		mc.options.fov = 70.0F;
		mc.options.bobView = true;
		mc.options.hudHidden = false;
		mc.options.perspective = 0;

		List<Map<String, Object>> records = new ArrayList<>();

		KeyBinding.releaseAllKeys();
		resetPlayer(mc, 0.5, 4.0, 0.5, 0.0F, 0.0F);
		settle(mc, 0, 45);
		zeroMotionState(mc);

		if (SLIM_ONLY) {
			capturePair(mc, outDir, "empty_slim", 0.0F, records);
			settle(mc, 7, 30);
			setLook(mc, 0.0F, 60.0F);
			tick(mc, 15);
			capturePair(mc, outDir, "map_p60_slim", 0.0F, records);
			Files.write(new File(outDir, "poses.json").toPath(),
					GSON.toJson(records).getBytes(StandardCharsets.UTF_8));
			Files.write(new File(outDir, "gl_matrices.json").toPath(),
					GSON.toJson(GL_MATRICES).getBytes(StandardCharsets.UTF_8));
			return;
		}

		capturePair(mc, outDir, "empty", 0.0F, records);

		KeyBinding.setKeyPressed(mc.options.sneakKey.getCode(), true);
		tick(mc, 5);
		capturePair(mc, outDir, "empty_sneak", 0.0F, records);
		KeyBinding.setKeyPressed(mc.options.sneakKey.getCode(), false);
		tick(mc, 5);

		mc.player.setInvisible(true);
		capturePair(mc, outDir, "empty_invis", 0.0F, records);
		mc.player.setInvisible(false);

		KeyBinding.onKeyPressed(mc.options.attackKey.getCode());
		tick(mc, 3);
		capturePair(mc, outDir, "empty_swing_t3", 0.0F, records);
		tick(mc, 1);
		capturePair(mc, outDir, "empty_swing_t4", 0.0F, records);
		capturePair(mc, outDir, "empty_swing_t4_p5", 0.5F, records);

		settle(mc, 1, 45);
		capturePair(mc, outDir, "sword_idle", 0.0F, records);

		KeyBinding.onKeyPressed(mc.options.attackKey.getCode());
		tick(mc, 3);
		capturePair(mc, outDir, "sword_swing_t3", 0.0F, records);
		tick(mc, 1);
		capturePair(mc, outDir, "sword_swing_t4", 0.0F, records);
		capturePair(mc, outDir, "sword_swing_t4_p5", 0.5F, records);

		settle(mc, 1, 15);
		KeyBinding.setKeyPressed(mc.options.useKey.getCode(), true);
		KeyBinding.onKeyPressed(mc.options.useKey.getCode());
		tick(mc, 5);
		capturePair(mc, outDir, "sword_block", 0.0F, records);
		KeyBinding.setKeyPressed(mc.options.useKey.getCode(), false);
		tick(mc, 5);

		settle(mc, 2, 45);
		capturePair(mc, outDir, "bow_idle", 0.0F, records);
		KeyBinding.setKeyPressed(mc.options.useKey.getCode(), true);
		KeyBinding.onKeyPressed(mc.options.useKey.getCode());
		tick(mc, 5);
		capturePair(mc, outDir, "bow_drawn_05", 0.0F, records);
		tick(mc, 8);
		capturePair(mc, outDir, "bow_drawn_13", 0.0F, records);
		tick(mc, 1);
		capturePair(mc, outDir, "bow_drawn_14", 0.0F, records);
		capturePair(mc, outDir, "bow_drawn_14_p5", 0.5F, records);
		tick(mc, 4);
		capturePair(mc, outDir, "bow_drawn_18", 0.0F, records);
		tick(mc, 2);
		capturePair(mc, outDir, "bow_drawn_20", 0.0F, records);
		KeyBinding.setKeyPressed(mc.options.useKey.getCode(), false);
		tick(mc, 25);

		settle(mc, 3, 45);
		capturePair(mc, outDir, "flat_apple", 0.0F, records);
		KeyBinding.setKeyPressed(mc.options.useKey.getCode(), true);
		KeyBinding.onKeyPressed(mc.options.useKey.getCode());
		tick(mc, 4);
		capturePair(mc, outDir, "eat_t04", 0.0F, records);
		tick(mc, 10);
		capturePair(mc, outDir, "eat_t14", 0.0F, records);
		tick(mc, 6);
		capturePair(mc, outDir, "eat_t20", 0.0F, records);
		capturePair(mc, outDir, "eat_t20_p5", 0.5F, records);
		KeyBinding.setKeyPressed(mc.options.useKey.getCode(), false);
		tick(mc, 5);

		settle(mc, 4, 45);
		capturePair(mc, outDir, "flat_potion", 0.0F, records);
		KeyBinding.setKeyPressed(mc.options.useKey.getCode(), true);
		KeyBinding.onKeyPressed(mc.options.useKey.getCode());
		tick(mc, 14);
		capturePair(mc, outDir, "drink_t14", 0.0F, records);
		tick(mc, 6);
		capturePair(mc, outDir, "drink_t20", 0.0F, records);
		KeyBinding.setKeyPressed(mc.options.useKey.getCode(), false);
		tick(mc, 5);

		mc.player.inventory.main[8] = new ItemStack(Item.byRawId(373), 1, 8194);
		settle(mc, 8, 45);
		KeyBinding.setKeyPressed(mc.options.useKey.getCode(), true);
		KeyBinding.onKeyPressed(mc.options.useKey.getCode());
		tick(mc, 20);
		capturePair(mc, outDir, "drink_swift_t20", 0.0F, records);
		KeyBinding.setKeyPressed(mc.options.useKey.getCode(), false);
		tick(mc, 5);
		mc.player.inventory.main[8] = new ItemStack(Item.byRawId(395), 1, 0);

		settle(mc, 5, 45);
		capturePair(mc, outDir, "block_stone", 0.0F, records);

		settle(mc, 6, 45);
		capturePair(mc, outDir, "flat_diamond", 0.0F, records);

		settle(mc, 7, 45);
		float[] mapPitches = {-20.0F, 0.0F, 20.0F, 45.0F, 60.0F, 90.0F};
		for (float p : mapPitches) {
			setLook(mc, 0.0F, p);
			tick(mc, 15);
			String tag = p < 0 ? ("m" + (int) (-p)) : String.valueOf((int) p);
			capturePair(mc, outDir, "map_p" + tag, 0.0F, records);
		}
		setLook(mc, 0.0F, 60.0F);
		tick(mc, 15);
		KeyBinding.onKeyPressed(mc.options.attackKey.getCode());
		tick(mc, 3);
		capturePair(mc, outDir, "map_swing_t3_p60", 0.0F, records);
		tick(mc, 1);
		capturePair(mc, outDir, "map_swing_p60", 0.0F, records);
		capturePair(mc, outDir, "map_swing_t4_p5_p60", 0.5F, records);
		tick(mc, 5);
		setLook(mc, 0.0F, 0.0F);
		tick(mc, 15);
		KeyBinding.onKeyPressed(mc.options.attackKey.getCode());
		tick(mc, 4);
		capturePair(mc, outDir, "map_swing_p0", 0.0F, records);
		tick(mc, 5);
		setLook(mc, 0.0F, 60.0F);
		tick(mc, 15);
		KeyBinding.setKeyPressed(mc.options.sneakKey.getCode(), true);
		tick(mc, 5);
		capturePair(mc, outDir, "map_p60_sneak", 0.0F, records);
		KeyBinding.setKeyPressed(mc.options.sneakKey.getCode(), false);
		tick(mc, 5);

		mc.player.setInvisible(true);
		capturePair(mc, outDir, "map_p60_invis", 0.0F, records);
		mc.player.setInvisible(false);

		Object hr = findHeldItemRenderer(mc.gameRenderer);
		if (hr != null) {
			setField(hr, "equipProgress", 0.75F);
			setField(hr, "lastEquipProgress", 0.75F);
			capturePair(mc, outDir, "map_equip_p60", 0.0F, records);
			setField(hr, "equipProgress", 1.0F);
			setField(hr, "lastEquipProgress", 1.0F);
		}

		resetPlayer(mc, 0.5, 4.0, 0.5, 0.0F, 0.0F);
		settle(mc, 1, 45);
		zeroMotionState(mc);
		mc.options.bobView = true;
		capturePair(mc, outDir, "walk_t00", 0.0F, records);
		KeyBinding.setKeyPressed(mc.options.forwardKey.getCode(), true);
		for (int t = 1; t <= 20; t++) {
			mc.tick();
			recordOnly(mc, String.format("walk_tick_%02d", t), 0.0F, records);
			if (t == 6 || t == 8 || t == 10 || t == 12 || t == 14 || t == 16 || t == 18 || t == 20) {
				String name = String.format("walk_t%02d", t);
				capturePair(mc, outDir, name, 0.0F, records);
				if (t == 10) {
					capturePair(mc, outDir, "walk_t10_p5", 0.5F, records);
				}
			}
			if (t == 12) {
				mc.options.bobView = false;
				capturePair(mc, outDir, "walk_nobob_t12", 0.0F, records);
				mc.options.bobView = true;
			}
		}
		KeyBinding.releaseAllKeys();

		resetPlayer(mc, 0.5, 4.0, 0.5, 0.0F, 0.0F);
		settle(mc, 1, 30);
		zeroMotionState(mc);
		mc.options.bobView = true;
		KeyBinding.setKeyPressed(mc.options.forwardKey.getCode(), true);
		KeyBinding.setKeyPressed(mc.options.sprintKey.getCode(), true);
		for (int t = 1; t <= 20; t++) {
			mc.tick();
			recordOnly(mc, String.format("sprint_tick_%02d", t), 0.0F, records);
			if (t == 5 || t == 10 || t == 15 || t == 20) {
				String name = String.format("sprint_t%02d", t);
				capturePair(mc, outDir, name, 0.0F, records);
			}
			if (t == 20) {
				mc.options.bobView = false;
				capturePair(mc, outDir, "sprint_nobob_t20", 0.0F, records);
				mc.options.bobView = true;
			}
		}
		KeyBinding.releaseAllKeys();

		for (int i = 0; i < 20; i++) {
			resetPlayer(mc, 0.5, 80.0, 0.5, 0.0F, 0.0F);
			mc.tick();
		}
		resetPlayer(mc, 0.5, 80.0, 0.5, 0.0F, 0.0F);
		zeroMotionState(mc);
		mc.player.onGround = false;
		mc.options.bobView = true;
		capturePair(mc, outDir, "fall_t00", 0.0F, records);
		for (int t = 1; t <= 20; t++) {
			mc.tick();
			recordOnly(mc, String.format("fall_tick_%02d", t), 0.0F, records);
			if (t == 5 || t == 10 || t == 15 || t == 20) {
				String name = String.format("fall_t%02d", t);
				capturePair(mc, outDir, name, 0.0F, records);
				if (t == 10) {
					capturePair(mc, outDir, "fall_t10_p5", 0.5F, records);
				}
			}
			if (t == 15) {
				mc.options.bobView = false;
				capturePair(mc, outDir, "fall_nobob_t15", 0.0F, records);
				mc.options.bobView = true;
			}
		}

		List<Map<String, Object>> extraTraces = new ArrayList<>();
		resetPlayer(mc, 0.5, 4.0, 0.5, 0.0F, 0.0F);
		settle(mc, 1, 20);
		recordOnly(mc, "equip_t00", 0.0F, extraTraces);
		mc.player.inventory.selectedSlot = 2;
		for (int t = 1; t <= 8; t++) {
			mc.tick();
			recordOnly(mc, String.format("equip_t%02d", t), 0.0F, extraTraces);
		}
		settle(mc, 1, 20);
		recordOnly(mc, "sway_t00", 0.0F, extraTraces);
		mc.player.yaw = 20.0F;
		mc.player.pitch = 10.0F;
		for (int t = 1; t <= 8; t++) {
			mc.tick();
			recordOnly(mc, String.format("sway_t%02d", t), 0.0F, extraTraces);
		}
		resetPlayer(mc, 0.5, 4.0, 0.5, 0.0F, 0.0F);
		settle(mc, 1, 20);
		zeroMotionState(mc);
		KeyBinding.setKeyPressed(mc.options.forwardKey.getCode(), true);
		KeyBinding.setKeyPressed(mc.options.sneakKey.getCode(), true);
		for (int t = 1; t <= 10; t++) {
			mc.tick();
			recordOnly(mc, String.format("sneak_walk_t%02d", t), 0.0F, extraTraces);
		}
		KeyBinding.releaseAllKeys();
		resetPlayer(mc, 0.5, 4.0, 0.5, 0.0F, 0.0F);
		settle(mc, 1, 20);
		zeroMotionState(mc);
		KeyBinding.setKeyPressed(mc.options.forwardKey.getCode(), true);
		KeyBinding.setKeyPressed(mc.options.jumpKey.getCode(), true);
		for (int t = 1; t <= 18; t++) {
			if (t == 2) {
				KeyBinding.setKeyPressed(mc.options.jumpKey.getCode(), false);
			}
			mc.tick();
			recordOnly(mc, String.format("jump_t%02d", t), 0.0F, extraTraces);
		}
		KeyBinding.releaseAllKeys();
		Files.write(new File(outDir, "extra_traces.json").toPath(),
				GSON.toJson(extraTraces).getBytes(StandardCharsets.UTF_8));

		mc.player.inventory.main[8] = new ItemStack(Item.byRawId(395), 1, 0);
		resetPlayer(mc, 0.5, 4.0, 0.5, 0.0F, 0.0F);
		settle(mc, 8, 20);
		capturePair(mc, outDir, "empty_map_item", 0.0F, records);

		settle(mc, 1, 15);
		mc.player.setInvisible(true);
		capturePair(mc, outDir, "sword_invis", 0.0F, records);
		mc.player.setInvisible(false);

		settle(mc, 0, 15);
		zeroMotionState(mc);
		mc.player.hurtTime = 5;
		mc.player.maxHurtTime = 10;
		mc.player.knockbackVelocity = 0.0F;
		capturePair(mc, outDir, "hurt_empty_t5", 0.0F, records);
		mc.player.hurtTime = 0;

		resetPlayer(mc, 19.5, 4.0, 19.5, 0.0F, 0.0F);
		settle(mc, 0, 10);
		zeroMotionState(mc);
		capturePair(mc, outDir, "underwater_empty", 0.0F, records);

		net.minecraft.entity.Entity cart = mc.world.getEntityById(2);
		if (cart != null) {
			resetPlayer(mc, -20.5, 4.0, 0.5, 0.0F, 0.0F);
			zeroMotionState(mc);
			mc.player.startRiding(cart);
			for (int t = 1; t <= 10; t++) {
				cart.prevX = cart.x;
				cart.prevY = cart.y;
				cart.prevZ = cart.z;
				cart.x += 0.3;
				cart.velocityX = 0.3;
				cart.velocityY = -0.2;
				cart.onGround = true;
				mc.tick();
				recordOnly(mc, String.format("ride_t%02d", t), 0.0F, extraTraces);
			}
			mc.player.startRiding(null);
		}
		Files.write(new File(outDir, "extra_traces.json").toPath(),
				GSON.toJson(extraTraces).getBytes(StandardCharsets.UTF_8));

		Files.write(new File(outDir, "poses.json").toPath(),
				GSON.toJson(records).getBytes(StandardCharsets.UTF_8));
		Files.write(new File(outDir, "gl_matrices.json").toPath(),
				GSON.toJson(GL_MATRICES).getBytes(StandardCharsets.UTF_8));
	}

	private static void setLook(MinecraftClient mc, float yaw, float pitch) {
		mc.player.yaw = yaw;
		mc.player.prevYaw = yaw;
		mc.player.pitch = pitch;
		mc.player.prevPitch = pitch;
	}

	private static void resetPlayer(MinecraftClient mc, double x, double y, double z, float yaw, float pitch) {
		mc.player.setSprinting(false);
		mc.player.updatePosition(x, y, z);
		mc.player.prevX = x;
		mc.player.prevY = y;
		mc.player.prevZ = z;
		mc.player.velocityX = 0.0;
		mc.player.velocityY = 0.0;
		mc.player.velocityZ = 0.0;
		setLook(mc, yaw, pitch);
	}

	private static void zeroMotionState(MinecraftClient mc) {
		setField(mc.player, "horizontalSpeed", 0.0F);
		setField(mc.player, "prevHorizontalSpeed", 0.0F);
		setField(mc.player, "strideDistance", 0.0F);
		setField(mc.player, "prevStrideDistance", 0.0F);
		setField(mc.player, "stepBobbingAmount", 0.0F);
		setField(mc.player, "prevStepBobbingAmount", 0.0F);
		setField(mc.player, "field_6752", 0.0F);
		setField(mc.player, "field_6753", 0.0F);
		setField(mc.gameRenderer, "movementFovMultiplier", 1.0F);
		setField(mc.gameRenderer, "lastMovementFovMultiplier", 1.0F);
	}

	private static void setField(Object obj, String name, Object value) {
		for (Class<?> c = obj.getClass(); c != null && c != Object.class; c = c.getSuperclass()) {
			try {
				Field f = c.getDeclaredField(name);
				f.setAccessible(true);
				f.set(obj, value);
				return;
			} catch (NoSuchFieldException ignored) {
			} catch (IllegalAccessException e) {
				throw new IllegalStateException(e);
			}
		}
	}

	private static Object getField(Object obj, String name) {
		for (Class<?> c = obj.getClass(); c != null && c != Object.class; c = c.getSuperclass()) {
			try {
				Field f = c.getDeclaredField(name);
				f.setAccessible(true);
				return f.get(obj);
			} catch (NoSuchFieldException ignored) {
			} catch (IllegalAccessException e) {
				throw new IllegalStateException(e);
			}
		}
		return null;
	}

	private static void settle(MinecraftClient mc, int slot, int ticks) {
		KeyBinding.releaseAllKeys();
		mc.player.inventory.selectedSlot = slot;
		for (int i = 0; i < ticks; i++) {
			if (mc.currentScreen != null) {
				mc.setScreen(null);
			}
			mc.focused = true;
			mc.tick();
		}
	}

	private static void tick(MinecraftClient mc, int ticks) {
		for (int i = 0; i < ticks; i++) {
			if (mc.currentScreen != null) {
				mc.setScreen(null);
			}
			mc.focused = true;
			mc.tick();
		}
	}

	private static int fboId(MinecraftClient mc) {
		Object fb = mc.getFramebuffer();
		for (Field f : fb.getClass().getDeclaredFields()) {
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

	private static void renderShot(MinecraftClient mc, File outDir, String name, float tickDelta) {
		if (mc.currentScreen != null) {
			mc.setScreen(null);
		}
		GL30.glBindFramebuffer(GL30.GL_FRAMEBUFFER, fboId(mc));
		GL11.glViewport(0, 0, Display.getWidth(), Display.getHeight());
		GL11.glClear(GL11.GL_COLOR_BUFFER_BIT | GL11.GL_DEPTH_BUFFER_BIT);
		mc.gameRenderer.render(tickDelta, System.nanoTime());
		ScreenshotUtils.saveScreenshot(outDir, name + ".png", Display.getWidth(), Display.getHeight(),
				mc.getFramebuffer());
		GL30.glBindFramebuffer(GL30.GL_FRAMEBUFFER, 0);
	}

	private static void capturePair(MinecraftClient mc, File outDir, String name, float tickDelta,
			List<Map<String, Object>> records) {
		setField(mc.gameRenderer, "renderHand", Boolean.TRUE);
		activePose = name;
		if (!FAST) {
			renderShot(mc, outDir, name, tickDelta);
		} else {
			if (mc.currentScreen != null) {
				mc.setScreen(null);
			}
			GL30.glBindFramebuffer(GL30.GL_FRAMEBUFFER, fboId(mc));
			GL11.glViewport(0, 0, Display.getWidth(), Display.getHeight());
			GL11.glClear(GL11.GL_COLOR_BUFFER_BIT | GL11.GL_DEPTH_BUFFER_BIT);
			mc.gameRenderer.render(tickDelta, System.nanoTime());
			GL30.glBindFramebuffer(GL30.GL_FRAMEBUFFER, 0);
		}
		activePose = null;
		if (!FAST) {
			setField(mc.gameRenderer, "renderHand", Boolean.FALSE);
			renderShot(mc, outDir, name + "_nohand", tickDelta);
			setField(mc.gameRenderer, "renderHand", Boolean.TRUE);
		}
		recordOnly(mc, name, tickDelta, records);
	}

	private static void recordOnly(MinecraftClient mc, String name, float tickDelta,
			List<Map<String, Object>> records) {
		Map<String, Object> rec = new LinkedHashMap<>();
		rec.put("name", name);
		rec.put("width", Display.getWidth());
		rec.put("height", Display.getHeight());
		rec.put("guiScale", mc.options.guiScale);
		rec.put("fov", mc.options.fov);
		rec.put("bobView", mc.options.bobView);
		rec.put("tickDelta", tickDelta);
		rec.put("slot", mc.player.inventory.selectedSlot);
		rec.put("x", mc.player.x);
		rec.put("y", mc.player.y);
		rec.put("z", mc.player.z);
		rec.put("prevX", mc.player.prevX);
		rec.put("prevY", mc.player.prevY);
		rec.put("prevZ", mc.player.prevZ);
		rec.put("vx", mc.player.velocityX);
		rec.put("vy", mc.player.velocityY);
		rec.put("vz", mc.player.velocityZ);
		rec.put("yaw", mc.player.yaw);
		rec.put("pitch", mc.player.pitch);
		rec.put("onGround", mc.player.onGround);
		rec.put("sprinting", mc.player.isSprinting());
		rec.put("usingItem", mc.player.isUsingItem());
		rec.put("itemUseTicks", mc.player.getItemUseTicks());
		rec.put("horizontalSpeed", getField(mc.player, "horizontalSpeed"));
		rec.put("prevHorizontalSpeed", getField(mc.player, "prevHorizontalSpeed"));
		rec.put("strideDistance", getField(mc.player, "strideDistance"));
		rec.put("prevStrideDistance", getField(mc.player, "prevStrideDistance"));
		rec.put("stepBobbingAmount", getField(mc.player, "stepBobbingAmount"));
		rec.put("prevStepBobbingAmount", getField(mc.player, "prevStepBobbingAmount"));
		rec.put("cameraPitch", getField(mc.player, "field_6753"));
		rec.put("prevCameraPitch", getField(mc.player, "field_6752"));
		rec.put("handSwingProgress", getField(mc.player, "handSwingProgress"));
		rec.put("lastHandSwingProgress", getField(mc.player, "lastHandSwingProgress"));
		rec.put("handSwingTicks", getField(mc.player, "handSwingTicks"));
		rec.put("handSwinging", getField(mc.player, "handSwinging"));
		rec.put("renderYaw", getField(mc.player, "renderYaw"));
		rec.put("lastRenderYaw", getField(mc.player, "lastRenderYaw"));
		rec.put("renderPitch", getField(mc.player, "renderPitch"));
		rec.put("lastRenderPitch", getField(mc.player, "lastRenderPitch"));
		rec.put("movementFovMultiplier", getField(mc.gameRenderer, "movementFovMultiplier"));
		rec.put("lastMovementFovMultiplier", getField(mc.gameRenderer, "lastMovementFovMultiplier"));
		Object firstPerson = findHeldItemRenderer(mc.gameRenderer);
		if (firstPerson != null) {
			rec.put("equipProgress", getField(firstPerson, "equipProgress"));
			rec.put("lastEquipProgress", getField(firstPerson, "lastEquipProgress"));
		}
		records.add(rec);
	}

	private static Object findHeldItemRenderer(Object gameRenderer) {
		for (Field f : gameRenderer.getClass().getDeclaredFields()) {
			if (!Modifier.isStatic(f.getModifiers())
					&& f.getType().getSimpleName().toLowerCase().contains("item")) {
				try {
					f.setAccessible(true);
					return f.get(gameRenderer);
				} catch (IllegalAccessException ignored) {
				}
			}
		}
		return null;
	}
}
