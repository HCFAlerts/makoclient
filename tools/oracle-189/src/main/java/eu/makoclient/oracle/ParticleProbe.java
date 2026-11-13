package eu.makoclient.oracle;

import java.io.File;
import java.io.IOException;
import java.lang.reflect.Field;
import java.lang.reflect.Modifier;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.LinkedHashMap;
import java.util.Map;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.particle.Particle;
import net.minecraft.client.texture.Sprite;
import net.minecraft.entity.Entity;
import net.minecraft.util.math.Box;

public final class ParticleProbe {
	private static final String OUT = System.getProperty("mako.particles.out");
	private static final long ATTACK_AT_MS = Long.getLong("mako.particles.attack", 40000L);
	private static final long END_AT_MS = Long.getLong("mako.particles.end", 47000L);
	private static final StringBuilder LOG = new StringBuilder();
	private static long joinedAt;
	private static int attacksDone;
	private static boolean written;

	private ParticleProbe() {
	}

	public static void added(Object particle) {
		if (OUT == null) {
			return;
		}
		MinecraftClient mc = MinecraftClient.getInstance();
		long marker = mc.world == null ? -1 : mc.world.getLastUpdateTime();
		StringBuilder line = new StringBuilder();
		line.append("marker=").append(marker).append(" class=").append(particle.getClass().getSimpleName());
		for (Class<?> c = particle.getClass(); c != null && c != Object.class; c = c.getSuperclass()) {
			if (c == Entity.class) {
				for (String name : new String[] {"x", "y", "z", "velocityX", "velocityY", "velocityZ"}) {
					append(line, c, particle, name);
				}
				break;
			}
			for (Field f : c.getDeclaredFields()) {
				if (!Modifier.isStatic(f.getModifiers()) && f.getType().isPrimitive()) {
					append(line, c, particle, f.getName());
				}
			}
		}
		LOG.append(line).append('\n');
	}

	public static Map<String, Object> state(Particle particle, boolean spawn) {
		Map<String, Object> s = new LinkedHashMap<>();
		if (spawn) {
			s.put("class", particle.getClass().getSimpleName());
		} else {
			s.put("removed", particle.removed);
		}
		s.put("x", bits(particle.x));
		s.put("y", bits(particle.y));
		s.put("z", bits(particle.z));
		s.put("vx", bits(particle.velocityX));
		s.put("vy", bits(particle.velocityY));
		s.put("vz", bits(particle.velocityZ));
		s.put("on_ground", particle.onGround);
		if (spawn) {
			s.put("no_clip", particle.noClip);
			Box box = particle.getBoundingBox();
			s.put("box", new String[] {bits(box.minX), bits(box.minY), bits(box.minZ), bits(box.maxX), bits(box.maxY), bits(box.maxZ)});
		}
		for (Class<?> c = particle.getClass(); c != Entity.class; c = c.getSuperclass()) {
			for (Field f : c.getDeclaredFields()) {
				if (Modifier.isStatic(f.getModifiers())) {
					continue;
				}
				String key = s.containsKey(f.getName()) ? c.getSimpleName() + "." + f.getName() : f.getName();
				try {
					f.setAccessible(true);
					Object value = f.get(particle);
					if (value instanceof Double) {
						s.put(key, bits((Double) value));
					} else if (value instanceof Float) {
						s.put(key, Integer.toHexString(Float.floatToRawIntBits((Float) value)));
					} else if (value instanceof Sprite) {
						s.put(key, ((Sprite) value).getName());
					} else if (value instanceof Number || value instanceof Boolean) {
						s.put(key, value);
					}
				} catch (ReflectiveOperationException e) {
					throw new IllegalStateException(e);
				}
			}
		}
		return s;
	}

	private static String bits(double value) {
		return Long.toHexString(Double.doubleToRawLongBits(value));
	}

	private static void append(StringBuilder line, Class<?> c, Object target, String name) {
		try {
			Field f = c.getDeclaredField(name);
			f.setAccessible(true);
			line.append(' ').append(c.getSimpleName()).append('.').append(name).append('=').append(f.get(target));
		} catch (ReflectiveOperationException e) {
			line.append(' ').append(name).append("=?");
		}
	}

	private static void attack(MinecraftClient mc, Entity target, String label, boolean falling) {
		LOG.append("# ").append(label).append('\n');
		mc.player.onGround = !falling;
		mc.player.fallDistance = falling ? 2.0F : 0.0F;
		mc.interactionManager.attackEntity(mc.player, target);
	}

	public static void beforeFrame(MinecraftClient mc) {
		if (OUT == null || mc.world == null || mc.player == null) {
			return;
		}
		long now = System.currentTimeMillis();
		if (joinedAt == 0) {
			joinedAt = now;
		}
		long since = now - joinedAt;
		Entity target = mc.world.getEntityById(10);
		if (target != null && since >= ATTACK_AT_MS && attacksDone == 0) {
			attacksDone = 1;
			attack(mc, target, "attack on ground", false);
		} else if (target != null && since >= ATTACK_AT_MS + 1500 && attacksDone == 1) {
			attacksDone = 2;
			attack(mc, target, "attack falling", true);
		} else if (target != null && since >= ATTACK_AT_MS + 3000 && attacksDone == 2) {
			attacksDone = 3;
			attack(mc, target, "attack falling with sharpness sword", true);
		}
		if (since >= END_AT_MS && !written) {
			written = true;
			try {
				Files.write(new File(OUT).toPath(), LOG.toString().getBytes(StandardCharsets.UTF_8));
			} catch (IOException e) {
				throw new IllegalStateException(e);
			}
			System.exit(0);
		}
	}
}
