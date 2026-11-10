package eu.makoclient.oracle;

import java.util.ArrayList;
import java.util.List;

final class Scenario {
	String name;
	Start start;
	int settle = 20;
	List<Box> blocks = new ArrayList<>();
	List<Step> steps = new ArrayList<>();

	static final class Start {
		double x;
		double y;
		double z;
		float yaw;
		float pitch;
	}

	static final class Box {
		int[] from;
		int[] to;
		int id;
		int meta;
	}

	static final class Step {
		int ticks;
		String keys = "";
		Float yaw;
		Float pitch;
		double[] velocity;
	}

	void validate(String file) {
		if (name == null || start == null || steps.isEmpty()) {
			throw new IllegalStateException(file + ": name, start and steps are required");
		}
		for (Box box : blocks) {
			if (box.from == null || box.to == null || box.from.length != 3 || box.to.length != 3) {
				throw new IllegalStateException(file + ": block boxes need from and to [x, y, z]");
			}
		}
		for (Step step : steps) {
			if (step.ticks <= 0 || !step.keys.matches("[WASDJNR]*")) {
				throw new IllegalStateException(file + ": steps need ticks > 0 and keys from WASDJNR");
			}
			if (step.velocity != null && step.velocity.length != 3) {
				throw new IllegalStateException(file + ": velocity needs [x, y, z]");
			}
		}
	}

	int totalTicks() {
		int total = 0;
		for (Step step : steps) {
			total += step.ticks;
		}
		return total;
	}

	Input inputAt(int tick) {
		int remaining = tick;
		for (Step step : steps) {
			if (remaining < step.ticks) {
				return new Input(step, remaining == 0);
			}
			remaining -= step.ticks;
		}
		throw new IllegalStateException("tick " + tick + " is past the end of " + name);
	}
}
