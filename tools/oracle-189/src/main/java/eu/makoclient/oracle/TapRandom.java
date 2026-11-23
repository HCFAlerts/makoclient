package eu.makoclient.oracle;

import java.lang.reflect.Field;
import java.lang.reflect.Modifier;
import java.util.Random;
import net.minecraft.entity.Entity;

final class TapRandom extends Random {
	private static final long MULTIPLIER = 0x5DEECE66DL;
	private static final long MASK = (1L << 48) - 1;
	private static Field field;

	private long state;

	private TapRandom(long seed) {
		super(seed);
		setSeed(seed);
	}

	@Override
	public synchronized void setSeed(long seed) {
		state = (seed ^ MULTIPLIER) & MASK;
	}

	@Override
	protected int next(int bits) {
		state = (state * MULTIPLIER + 0xBL) & MASK;
		return (int) (state >>> (48 - bits));
	}

	long state() {
		return state;
	}

	static TapRandom of(Entity entity) {
		try {
			Field f = field();
			Object current = f.get(entity);
			if (current instanceof TapRandom) {
				return (TapRandom) current;
			}
			TapRandom tap = new TapRandom(entity.getEntityId());
			f.set(entity, tap);
			return tap;
		} catch (IllegalAccessException e) {
			throw new IllegalStateException(e);
		}
	}

	private static Field field() {
		if (field == null) {
			Field found = null;
			for (Field f : Entity.class.getDeclaredFields()) {
				if (f.getType() == Random.class && !Modifier.isStatic(f.getModifiers())) {
					if (found != null) {
						throw new IllegalStateException("more than one Random field on Entity");
					}
					found = f;
				}
			}
			if (found == null) {
				throw new IllegalStateException("no Random field on Entity");
			}
			found.setAccessible(true);
			field = found;
		}
		return field;
	}
}
